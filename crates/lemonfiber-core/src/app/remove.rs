//! Taking somebody out of the household, and saying what that costs first.
//!
//! A household member exists on two services: the media server holds the account they
//! watch with, and the request service holds one they ask through. Removing somebody has
//! to reach both, or they keep half of what they were given.
//!
//! **The media server goes first.** The request service authenticates *through* it, so
//! once the first account is gone the second cannot be signed into either way — a
//! failure after that leaves something tidy-up-able rather than somebody who can still
//! watch. The other order has the opposite failure, and it is the one that matters.
//!
//! **Nothing happens until its offer is answered**, because none of it can be undone.
//! What a reading says is the whole answer: every figure in it is knowable without
//! removing anybody, and the removal reads it again when it runs and refuses where
//! anything moved, so a yes agrees to the cost that was read.

use crate::accesses::{on_record, OnRecord};
use crate::app::invite::standing::{closed, Back};
use crate::app::Ctx;
use crate::error::codes::remove::REMOVAL_MOVED;
use crate::model::{HouseholdRemoval, NotTakenBack, Revoked};
use crate::ports::service::{Member, TakenOut};

/// The parts a removal's offer is named over, in the order it is built.
const OFFERED: [&str; 3] = [
    "their account",
    "their requests",
    "the request service's account",
];

/// Remove somebody from the household, or — until its offer is answered — say what that
/// would cost.
///
/// # Errors
///
/// Returns a [`Problem`](crate::error::Problem) where the stack has no media server,
/// where it will not answer, where nobody is named, where nobody by that name is here,
/// where the account named administers the server, or where the offer answered is not
/// the one a reading makes now.
pub(crate) async fn remove(
    ctx: &Ctx,
    name: String,
    agreement: Option<&str>,
) -> Result<HouseholdRemoval, Box<crate::error::Problem>> {
    // Trimmed for the same reason an invitation is: the media server keeps the spaces
    // and treats the result as a different person, so `ana ` would find nobody while an
    // account plainly called `ana` sits in the list.
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err(Box::new(nobody_named()));
    }
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(crate::error::Diagnose::problem(&err)))?;
    let Some(server) = super::targets::identity(ctx, &manifest).await else {
        return Err(Box::new(no_media_server()));
    };
    let Ok(household) = server.household().await else {
        return Err(Box::new(unreadable()));
    };

    let member = here(&household, &name).or_else(|| half_gone(ctx, &household, &name));
    let Some(member) = member else {
        return Err(Box::new(nobody_here(&name)));
    };
    // Refused here rather than left to the media server. It does refuse — but with a
    // `400` where another administrator remains and a `500` where this is the last
    // account, and a stack trace is not a refusal anybody can act on. It is also the
    // account this program signs in as, so removing it would take away the credential
    // every other command depends on.
    if member.access.administrator {
        return Err(Box::new(runs_the_server(&member.name)));
    }

    let asking = super::targets::household_requests(ctx, &manifest).await;
    let kept = crate::household::run::as_owner::kept(ctx);
    let outside = super::targets::accounts_at(ctx, &manifest);
    let mut cost = what_it_costs(asking.as_ref(), &member, &kept, outside).await;
    let standing = offer(&member, &cost);

    let Some(answered) = agreement else {
        return Ok(cost.into_report(member.name, false, Revoked::Nothing, standing));
    };
    let moved = crate::agreement::differs(answered, &standing, &OFFERED);
    if !moved.is_empty() {
        return Err(Box::new(offer_moved(&member.name, &moved, &standing)));
    }

    let began = ctx.stamp();
    crate::accesses::noted(ctx, &member, &mut |access| access.removing = Some(began))?;
    crate::screening::leaving(ctx, &manifest, &member.id).await;
    let removing = vec![(member.clone(), Back::Removed)];
    if let Some(left) = closed(server.as_ref(), removing).await.left.first() {
        return Err(Box::new(would_not_remove(left)));
    }
    crate::screening::grants::forgotten(ctx, &member.id);
    ctx.narrator.removed(&member.id).await;
    let revoked =
        also_from_the_request_service(asking.as_ref(), &cost.held, &mut cost.findings).await;
    if revoked == Revoked::Everywhere {
        let _ = crate::accesses::noted(ctx, &member, &mut |access| access.removing = None);
    }

    Ok(cost.into_report(member.name, true, revoked, standing))
}

/// The offer a reading of this removal makes: their account, their requests and the
/// request service's account, each named apart so a refusal can say which moved.
fn offer(member: &Member, cost: &Cost) -> String {
    let requests = cost.requests.to_string();
    let held = match &cost.held {
        Held::Account(id) => id.as_str(),
        Held::None => "none",
        Held::NoService => "no request service",
        Held::Unreadable => "unread",
    };
    let account = [
        member.id.as_str(),
        &member.name,
        taken_out_word(member.taken_out),
    ];
    crate::agreement::parted(&[&account, &[&requests], &[held]])
}

/// What taking somebody out does to their account at `host`, said after "which" or "This".
pub(crate) fn becomes(host: &str, taken_out: TakenOut) -> String {
    let again = "inviting them again may not bring the same account back";
    match taken_out {
        TakenOut::Deleted => format!("deletes their account at {host}, and {again}"),
        TakenOut::Kept => {
            format!("ends their access here and leaves their account at {host}")
        }
        TakenOut::NotKnown => format!("may delete their account at {host}, and {again}"),
    }
}

/// `taken_out` as an offer holds it.
const fn taken_out_word(taken_out: TakenOut) -> &'static str {
    match taken_out {
        TakenOut::Deleted => "deleted",
        TakenOut::Kept => "kept",
        TakenOut::NotKnown => "not known",
    }
}

/// A removal answering a reading of its cost that has since moved.
fn offer_moved(name: &str, moved: &[&str], standing: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        REMOVAL_MOVED,
        format!(
            "That removal was agreed to against a different reading of what removing {name} costs"
        ),
        format!(
            "Since it was read, {} changed, so nobody was removed. Agreeing to it now would \
             be agreeing to a cost nobody read.",
            moved.join(" and ")
        ),
        crate::error::Remedy::new(
            "Read what removing them costs again, and answer the name it prints",
        )
        .with_detail(format!("the offer standing now is {standing}")),
    )
    .in_state(crate::error::State::Guided)
}

/// What removing this member takes, read before anything is written.
///
/// Every figure is knowable without removing anybody, which is what the unconfirmed run
/// exists to say — and what makes the confirmation it asks for worth asking.
struct Cost {
    /// What the request service holds for them, if it holds anything or would say.
    held: Held,
    /// How many requests go with them.
    requests: usize,
    /// What could not be read, and anything else worth the operator's attention.
    findings: Vec<String>,
    /// The host outside the stack that holds their account, where one does.
    outside: Option<String>,
    /// What this does to their account where it is held.
    taken_out: TakenOut,
}

impl Cost {
    /// The same cost as the answer a surface renders, once its fate is known.
    fn into_report(
        self,
        name: String,
        confirmed: bool,
        revoked: Revoked,
        offer: String,
    ) -> HouseholdRemoval {
        HouseholdRemoval {
            rehearsed: false,
            name,
            confirmed,
            offer,
            requests: self.requests,
            asks_through_the_request_service: matches!(self.held, Held::Account(_)),
            watch_history: self.outside.as_ref().map_or_else(
                || watch_history(revoked).to_owned(),
                |host| format!("What becomes of their watch history at {host} is not known."),
            ),
            own_account: self.outside,
            taken_out: self.taken_out,
            revoked,
            findings: self.findings,
        }
    }
}

/// What removing somebody does to their watch history, before it is done.
const HISTORY_GOES: &str = "Their watch history goes with the account, and cannot be got back.";

/// What removing somebody did to their watch history, once the account is gone.
const HISTORY_WENT: &str = "Their watch history went with the account, and cannot be got back.";

/// What became of their watch history, read off how far the removal got.
const fn watch_history(revoked: Revoked) -> &'static str {
    match revoked {
        Revoked::Everywhere | Revoked::MediaServerOnly => HISTORY_WENT,
        Revoked::Nothing => HISTORY_GOES,
    }
}

/// Read what removing them takes, touching nothing.
async fn what_it_costs(
    asking: Option<&super::targets::HouseholdAccess>,
    member: &Member,
    kept: &crate::household::run::as_owner::Kept,
    outside: Option<String>,
) -> Cost {
    let mut findings: Vec<String> = outside
        .iter()
        .map(|host| format!("This {}.", becomes(host, member.taken_out)))
        .collect();
    let held = match asking {
        Some(access) => their_account(access, member).await,
        None => Held::NoService,
    };
    if matches!(held, Held::Unreadable) {
        findings.push(
            "the request service could not be asked what it holds for them, so what it \
             holds is not counted and not removed"
                .to_owned(),
        );
    }
    let requests = match asking {
        Some(access) => theirs(access, member, kept).await,
        None => 0,
    };
    Cost {
        held,
        requests,
        findings,
        outside,
        taken_out: member.taken_out,
    }
}

/// Take the request service's account too, where it holds one.
///
/// Second, and best-effort by design: the account left here cannot be signed into now
/// that the one it authenticates through is gone, so a failure is untidiness rather than
/// access. Reported so the next run takes it.
async fn also_from_the_request_service(
    asking: Option<&super::targets::HouseholdAccess>,
    held: &Held,
    findings: &mut Vec<String>,
) -> Revoked {
    let (access, id) = match (asking, held) {
        (Some(access), Held::Account(id)) => (access, id),
        // A service that would not say what it holds may hold an account for them, and
        // removal is not complete until it is known not to. Said as the middle state
        // rather than rounded up: the one this feature refuses to leave behind is the one
        // rounding would hide.
        (_, Held::Unreadable) => return Revoked::MediaServerOnly,
        // Nothing there to revoke, so nothing is outstanding.
        _ => return Revoked::Everywhere,
    };
    if access.requests.remove_member(id).await.is_ok() {
        return Revoked::Everywhere;
    }
    findings.push(
        "the request service still holds an account for them. They cannot sign in to it \
         — it authenticates through the media server, which is gone — but run this again \
         to take it"
            .to_owned(),
    );
    Revoked::MediaServerOnly
}

/// What the request service holds for somebody.
enum Held {
    /// An account, by the identifier this service knows it as.
    Account(String),
    /// None, so there is nothing to take away.
    None,
    /// There is no request service on this stack at all.
    NoService,
    /// It would not say, which is neither of the above and must not read as either.
    Unreadable,
}

/// The account the request service holds for this member, where it holds one.
async fn their_account(access: &super::targets::HouseholdAccess, member: &Member) -> Held {
    if access.requests.answers().await.is_err() {
        return Held::Unreadable;
    }
    match access.requests.member_for(&member.id).await {
        Ok(Some(id)) => Held::Account(id),
        Ok(None) => Held::None,
        Err(_) => Held::Unreadable,
    }
}

/// How many requests this member has made, as the request service records them, those
/// `kept` names as filed for them as the owner counted as theirs.
///
/// Counted by the media server's id wherever a record carries one, because the name the
/// request service shows is the requester's own to change; a record carrying none is
/// counted by name, matched without regard to case for the same reason the account was.
async fn theirs(
    access: &super::targets::HouseholdAccess,
    member: &Member,
    kept: &crate::household::run::as_owner::Kept,
) -> usize {
    let id = member.id.to_lowercase();
    let name = member.name.to_lowercase();
    access.requests.requests().await.map_or(0, |requests| {
        kept.attributed(requests)
            .iter()
            .filter(|request| {
                request.member_id.as_ref().map_or_else(
                    || request.member.to_lowercase() == name,
                    |by| by.to_lowercase() == id,
                )
            })
            .count()
    })
}

/// Somebody called `name` whom an earlier run began to take out and did not finish, and whom
/// `household` holds no more: what is left of them elsewhere is taken by this one.
fn half_gone(ctx: &Ctx, household: &[Member], name: &str) -> Option<Member> {
    let OnRecord::Read(held) = on_record(ctx) else {
        return None;
    };
    let asked = name.to_lowercase();
    let (id, access) = held.accounts.into_iter().find(|(id, access)| {
        access.removing.is_some()
            && access.name.to_lowercase() == asked
            && !household.iter().any(|member| member.id == *id)
    })?;
    Some(Member {
        id,
        name: access.name,
        ..Member::default()
    })
}

/// The account this is about, matched the way the media server matches names.
///
/// Without regard to case, because the server treats two names differing only in case as
/// one person — so an exact match would miss the account and report nobody by that name
/// while it sits plainly in the list.
fn here(household: &[Member], name: &str) -> Option<Member> {
    let asked = name.to_lowercase();
    household
        .iter()
        .find(|member| member.name.to_lowercase() == asked)
        .cloned()
}

/// Said where the removal is for nobody: the name is blank, or only spaces.
fn nobody_named() -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::remove::NOBODY_NAMED,
        "no name was given, so there is nobody to remove",
        "Removing somebody takes the name their account is held under",
        crate::error::Remedy::new("Name the person, as they appear in lemonfiber household"),
    )
}

/// Said where the stack holds no media server: there is no account to remove.
fn no_media_server() -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::remove::NO_MEDIA_SERVER,
        "this stack has no media server, so there is no household to remove anybody from",
        "A household member is an account on the media server; without one there is \
         nobody to take away",
        crate::error::Remedy::new("Add a media server to the stack and run setup"),
    )
}

/// Said where the media server will not say who it holds.
fn unreadable() -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::remove::UNREADABLE,
        "the media server would not say who holds an account, so nobody was removed",
        "Removing somebody starts by finding their account, and that read did not answer",
        crate::error::Remedy::new("Check the media server is running, then run this again"),
    )
}

/// Said where nobody by that name is in the household.
fn nobody_here(name: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::remove::NOBODY_HERE,
        format!("nobody called {name} is in this household"),
        "Nothing was removed. The name has to match an account the media server holds, \
         though not its capitalisation",
        crate::error::Remedy::new("Run lemonfiber household to see who is here"),
    )
}

/// Said where the account named administers the server.
fn runs_the_server(name: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::remove::RUNS_THE_SERVER,
        format!("{name} administers the media server, so it is not an account to remove"),
        "The media server refuses to be left without an administrator, and this is also \
         the account lemonfiber signs in as — removing it would take away what every \
         other command depends on",
        crate::error::Remedy::new(
            "Remove a household member instead; to hand the server to somebody else, do \
             it in the media server's own settings first",
        ),
    )
}

/// Said where the media server still holds the account afterwards, or that cannot be read.
fn would_not_remove(left: &NotTakenBack) -> crate::error::Problem {
    let name = &left.name;
    let summary = if left.known {
        format!("the media server would not remove {name}, so nothing was removed")
    } else {
        format!(
            "whether the media server removed {name} is not known, since it could not be read \
             afterwards"
        )
    };
    crate::error::Problem::new(
        crate::error::codes::remove::WOULD_NOT_REMOVE,
        summary,
        "Nothing else was touched: the request service is only asked once the media \
         server's account is gone",
        crate::error::Remedy::new("Check the media server is running, then run this again"),
    )
}
