//! What the media server already holds where an invitation is going, and what has run out.
//!
//! Apart from the errand above because it is about the accounts already there rather than
//! the one being offered. Both halves of the offer turn on it: whether there is already an
//! account under this name decides whether the run is making one or dating an existing one
//! again, and which accounts have run past their window decides what the run sweeps away
//! on its way through.

use std::collections::BTreeSet;

use crate::app::Ctx;
use crate::invitation::{
    offered, on_record, on_record_beside, run_out, Offered, Offers, Spent, HOURS_OF_RECORD,
    HOURS_TO_CLAIM,
};
use crate::model::InvitationStanding;
use crate::ports::service::Member;

/// What was found where the invitation was going.
pub(crate) fn standing_of(already: Option<&Member>) -> InvitationStanding {
    match already {
        Some(member) if member.claimed => InvitationStanding::Joined,
        // Unclaimed, but somebody has been in it: their password was taken off rather
        // than an offer they never took up. Told apart because the message differs —
        // nobody is being invited, and what they need to hear is that a password they
        // had has stopped working.
        Some(member) if member.last_seen.is_some() => InvitationStanding::Reset,
        Some(_) => InvitationStanding::Waiting,
        None => InvitationStanding::Made,
    }
}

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

/// Whether offering this account again starts its window afresh.
///
/// It does unless an offer of this program's still stands on it: where the window has run
/// out, where the account is one this program never offered, and where it is switched off.
pub(crate) fn renews(held: &Held, member: &Member) -> bool {
    !member.claimed && !held.standing.contains(&member.id)
}

/// What the media server holds right now, as this command needs to see it.
pub(crate) struct Held {
    /// Every account it has, claimed or not; nothing where it would not say.
    pub(crate) household: Option<Vec<Member>>,
    /// The invitations among them that have run out.
    pub(crate) spent: Spent,
    /// The accounts an offer of this program's still stands on.
    pub(crate) standing: BTreeSet<String>,
    /// What this program had recorded offering before the household was read.
    pub(crate) offers: Offers,
}

/// The invitations nobody claimed in time, as the media server holds them now.
///
/// Best-effort: a media server that will not answer is not a reason to refuse the
/// invitation the operator asked for. The sweep runs again next time. **Nothing has run
/// out where the server's record is not read**, because that record is what tells an account
/// still as it was offered from one somebody has had since. A household it would not name is
/// no household at all, never an empty one.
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
            standing: BTreeSet::new(),
            offers,
        });
    };
    let offers = on_record_beside(ctx, &household)?;
    let records = server.when_invited(ctx.hours_ago(HOURS_OF_RECORD)).await;
    let waiting = offered(
        household.clone(),
        records.as_deref().unwrap_or_default(),
        &offers,
    );
    // A declined invitation is kept until the operator acts on it, so the sweep goes
    // around it, as it does around the one being offered.
    let declined = super::declining::declined(ctx, &offers).await;
    let cutoff = ctx.hours_ago(HOURS_TO_CLAIM);
    let standing = waiting
        .iter()
        .filter(|one| one.at.is_some_and(|at| at >= cutoff))
        .map(|one| one.member.id.clone())
        .collect();
    let undeclined: Vec<_> = waiting
        .into_iter()
        .filter(|one| records.is_ok() && !declined.contains(&one.member.id))
        .collect();
    Ok(Held {
        household: Some(household),
        spent: run_out(&undeclined, cutoff),
        standing,
        offers,
    })
}

/// What the sweep did, account by account.
#[derive(Debug, Default)]
pub(crate) struct Taken {
    /// The offers nobody took up, removed.
    pub(crate) withdrawn: Vec<String>,
    /// The accounts somebody had been in, switched off and kept.
    pub(crate) suspended: Vec<String>,
    /// The ones that ran out and are still there: the media server would not take them back,
    /// or would not say how they stand now.
    pub(crate) refused: Vec<String>,
}

/// Take back the invitations that have run out, naming the ones actually taken.
///
/// **Judged again just before**, on what the media server and this program's own record
/// hold now: an account claimed, signed in to or offered again since `spent` was read is
/// treated as it stands now. A server that refuses one is not reported as having given it
/// back: the operator reads this list as what is gone.
pub(crate) async fn take_back(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
    spent: &Spent,
) -> Taken {
    let mut taken = Taken::default();
    if spent.every().next().is_none() {
        return taken;
    }
    let (Ok(household), Ok(records)) = (
        server.household().await,
        server.when_invited(ctx.hours_ago(HOURS_OF_RECORD)).await,
    ) else {
        taken.refused = spent.every().map(|gone| gone.member.name.clone()).collect();
        return taken;
    };
    let Ok(offers) = on_record(ctx) else {
        taken.refused = spent.every().map(|gone| gone.member.name.clone()).collect();
        return taken;
    };
    let due: Vec<_> = offered(household, &records, &offers)
        .into_iter()
        .filter(|one| spent.every().any(|gone| gone.member.id == one.member.id))
        .collect();
    let now = run_out(&due, ctx.hours_ago(HOURS_TO_CLAIM));
    for Offered { member, .. } in now.withdrawn {
        let done = server.withdraw(&member.id).await.is_ok();
        filed(member.name, done, &mut taken.withdrawn, &mut taken.refused);
    }
    for Offered { member, .. } in now.suspended {
        let done = server.suspend(&member.id).await.is_ok();
        filed(member.name, done, &mut taken.suspended, &mut taken.refused);
    }
    taken
}

/// File `name` under what became of it.
fn filed(name: String, done: bool, gone: &mut Vec<String>, refused: &mut Vec<String>) {
    if done {
        gone.push(name);
    } else {
        refused.push(name);
    }
}
