//! What the media server already holds where an invitation is going, and what has run out.
//!
//! Apart from the errand above because it is about the accounts already there rather than
//! the one being offered. Both halves of the offer turn on it: whether there is already an
//! account under this name decides whether the run is making one or dating an existing one
//! again, and which accounts have run past their window decides what the run sweeps away
//! on its way through.

use crate::accesses::judging::judged;
use crate::app::Ctx;
use crate::invitation::{offered, on_record, run_out, Offers, Spent, HOURS_TO_CLAIM};
use crate::model::NotTakenBack;
use crate::ports::service::Member;

/// The account this invitation is for, where the household already holds one.
///
/// **Matched without regard to case**, because the media server refuses a second
/// account whose name differs from an existing one only in case — so a match missed
/// here walks straight into the refusal this exists to prevent, and the operator is
/// handed the server's own word for it, which is `400`.
///
/// **The ones that have run out are counted too**, and that is the whole of offering
/// an expired invitation again without making somebody a second time. The account is
/// already theirs; what has run out is the window on it, and a window is restarted by
/// dating the invitation again rather than by building a new account to carry it. Left
/// out, this run would withdraw the account — which is to say delete it — and then make
/// another under the same name with a different identifier, so anything already linked
/// to them would be linked to somebody who no longer exists.
pub(crate) fn already_here<'a>(held: &'a Held, name: &str) -> Option<&'a Member> {
    let asked = name.to_lowercase();
    held.household
        .iter()
        .flatten()
        .find(|member| member.name.to_lowercase() == asked)
}

/// What the media server holds right now, as this command needs to see it.
pub(crate) struct Held {
    /// Every account it has, claimed or not; nothing where it would not say.
    pub(crate) household: Option<Vec<Member>>,
    /// The invitations among them that have run out.
    pub(crate) spent: Spent,
    /// What this program had recorded offering before the household was read.
    pub(crate) offers: Offers,
}

/// The invitations nobody took up in time, as the media server holds them now.
///
/// Best-effort: a media server that will not answer is not a reason to refuse the
/// invitation the operator asked for. The sweep runs again next time. **Nothing has run
/// out where it cannot be told whether somebody took it up.** A household the server would
/// not name is no household at all, never an empty one, and neither is a record of offers
/// that cannot be read an empty record.
///
/// **Reading and acting are separate** so that a rehearsal can do the first without
/// the second — the whole of what `--dry-run` promises is that the second does not
/// happen, and a sweep that removed accounts on the way to saying what it would do
/// would be the flag doing the damage it exists to prevent.
///
/// # Errors
///
/// Where the record of offers cannot be read: whose account was offered is then not known.
pub(crate) async fn held(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
) -> Result<Held, Box<crate::error::Problem>> {
    let offers = on_record(ctx)?;
    let Ok(household) = server.household().await else {
        return Ok(Held {
            household: None,
            spent: Spent::default(),
            offers,
        });
    };
    let judged = judged(ctx, server, household, &offers).await;
    let waiting = offered(&judged, &offers);
    // A declined invitation is kept until the operator acts on it, so the sweep goes
    // around it, as it does around the one being offered.
    let declined = super::declining::declined(ctx, &offers).await;
    let cutoff = ctx.hours_ago(HOURS_TO_CLAIM);
    let undeclined: Vec<_> = waiting
        .into_iter()
        .filter(|one| !declined.contains(&one.member.id))
        .collect();
    Ok(Held {
        household: Some(judged.accounts),
        spent: run_out(&undeclined, cutoff),
        offers,
    })
}

/// What the sweep did, account by account.
#[derive(Debug, Default)]
pub(crate) struct Taken {
    /// The accounts made for an offer nobody took up, removed.
    pub(crate) withdrawn: Vec<String>,
    /// The accounts somebody had been in or that were there before, switched off and kept.
    pub(crate) suspended: Vec<String>,
    /// The ones that ran out and are still there: the media server would not take them back,
    /// or would not say how they stand now.
    pub(crate) left: Vec<NotTakenBack>,
}

/// How many times an account is taken back before it is said not to be.
const TRIES: usize = 2;

/// Take back the invitations that have run out, naming the ones actually taken.
///
/// **Judged again just before**, on what the media server and this program's own record
/// hold now: an account claimed, signed in to or offered again since `spent` was read is
/// treated as it stands now. What became of each is read back rather than taken from the
/// server's word, and one that is still there is taken back once more.
pub(crate) async fn take_back(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
    spent: &Spent,
) -> Taken {
    if spent.every().next().is_none() {
        return Taken::default();
    }
    let read = (server.household().await, crate::invitation::on_record(ctx));
    let (Ok(household), Ok(offers)) = read else {
        let left = spent
            .every()
            .map(|gone| not_taken_back(&gone.member, false))
            .collect();
        return Taken {
            left,
            ..Taken::default()
        };
    };
    let judged = judged(ctx, server, household, &offers).await;
    let due: Vec<_> = offered(&judged, &offers)
        .into_iter()
        .filter(|one| spent.every().any(|gone| gone.member.id == one.member.id))
        .collect();
    let now = run_out(&due, ctx.hours_ago(HOURS_TO_CLAIM));
    let removing = now.withdrawn.into_iter();
    let closing = now.suspended.into_iter();
    let waiting = removing
        .map(|one| (one.member, Back::Removed))
        .chain(closing.map(|one| (one.member, Back::SwitchedOff)))
        .collect();
    closed(server, waiting).await
}

/// How an account is taken back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Back {
    /// It is removed.
    Removed,
    /// It is switched off and kept.
    SwitchedOff,
}

/// Take each account in `waiting` back, and name what became of it by what the media server
/// holds afterwards: one that is still there is taken back once more before it is said to be.
pub(crate) async fn closed(
    server: &dyn crate::ports::service::Household,
    mut waiting: Vec<(Member, Back)>,
) -> Taken {
    let mut taken = Taken::default();
    let mut stands = None;
    for _ in 0..TRIES {
        if waiting.is_empty() {
            break;
        }
        for (member, back) in &waiting {
            let _ = match back {
                Back::Removed => server.withdraw(&member.id).await,
                Back::SwitchedOff => server.suspend(&member.id).await,
            };
        }
        stands = server.household().await.ok();
        if let Some(household) = &stands {
            waiting.retain(|(member, back)| !filed(member, *back, household, &mut taken));
        }
    }
    let known = stands.is_some();
    taken.left = waiting
        .iter()
        .map(|(member, _)| not_taken_back(member, known))
        .collect();
    taken
}

/// File `member` under what became of it as `household` has it now, and answer whether it was
/// taken `back`: gone, or switched off where that was asked.
fn filed(member: &Member, back: Back, household: &[Member], taken: &mut Taken) -> bool {
    match household.iter().find(|one| one.id == member.id) {
        None => taken.withdrawn.push(member.name.clone()),
        Some(one) if back == Back::SwitchedOff && one.access.disabled => {
            taken.suspended.push(member.name.clone());
        }
        Some(_) => return false,
    }
    true
}

/// The account of `member`, said not to be taken back, and whether it is `known` that it can
/// still be opened.
fn not_taken_back(member: &Member, known: bool) -> NotTakenBack {
    NotTakenBack {
        name: member.name.clone(),
        known,
    }
}
