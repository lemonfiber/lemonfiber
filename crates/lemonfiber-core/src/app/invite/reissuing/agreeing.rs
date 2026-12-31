//! Whether a reset is agreed to, and by what.
//!
//! The command line holds its question open itself. Over the web API what was read and the
//! answer to it are two requests, so the reading names itself and nothing but that name is a
//! yes: somebody who only asks what a reset comes to never takes a password off.

use super::AskedWhere;
use crate::accesses::Last;
use crate::app::{Ctx, Reissuing};
use crate::error::codes::reissue::REISSUE_MOVED;
use crate::error::{Problem, Remedy, State};
use crate::invitation::Offer;
use crate::model::{DeviceShutOut, ResetSignedOut};
use crate::ports::service::Member;

/// The parts an offer is named over, in the order it is built, as a refusal names them.
const OFFERED: [&str; 3] = [
    "their account",
    "what was asked",
    "where they would be signed out",
];

/// The parts of the offer to keep a lost device out without a reset: another number of them than
/// a reset's, so a yes to the one is never a yes to the other.
const OFFERED_WITHOUT: [&str; 2] = ["what would be done", "what that comes to"];

/// How many minutes an offer is good for. A password somebody chose at the media server itself
/// moves nothing that is read here, so a reading older than this is read again.
const GOOD_FOR_MINUTES: u64 = 15;

/// How many seconds a minute has.
const MINUTE: u64 = 60;

/// What may be done now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Agreed {
    /// It is agreed to.
    Yes,
    /// Only what it comes to is to be said, with the offer that agrees to it, where one does.
    Said(Option<String>),
}

/// What a reset is made of, as it was read.
#[derive(Clone, Copy)]
pub(super) struct Read<'r> {
    /// Whose account.
    pub(super) member: &'r Member,
    /// When it was last given a password.
    pub(super) last: Last,
    /// The invitation out for it, where there is one.
    pub(super) offer: Option<&'r Offer>,
    /// Where its person would be signed out.
    pub(super) places: &'r [ResetSignedOut],
}

/// Whether the reset `asked`, of what was `read`, is agreed to. What it names moves with every
/// reset and every password chosen, so an offer that was acted on is good for nothing more.
///
/// # Errors
///
/// Where the offer answered is not the one this reading makes.
pub(super) fn to_reset(
    ctx: &Ctx,
    asked: &Reissuing,
    read: Read<'_>,
) -> Result<Agreed, Box<Problem>> {
    let Read {
        member,
        last,
        offer,
        places,
    } = read;
    let word = |is_so: bool| if is_so { "yes" } else { "no" };
    let last = last.words();
    let offered = offer.map_or_else(String::new, |offer| offer.offered.seconds().to_string());
    let claim = offer
        .and_then(|offer| offer.claim.as_ref())
        .map_or("", |claim| claim.as_str());
    let mut account = vec![
        member.id.as_str(),
        &member.name,
        word(member.claimed),
        word(member.access.disabled),
        &offered,
        claim,
    ];
    account.extend(last.iter().map(String::as_str));
    let forms = [word(asked.with_code), word(asked.lost)];
    let signed_out: Vec<&str> = places.iter().map(|place| place.said.as_str()).collect();
    let standing = crate::agreement::parted(&[&account, &forms, &signed_out]);
    agreed(ctx, asked, (standing, &OFFERED))
}

/// Whether keeping a lost device out is agreed to where nothing can be reset, `would` being what
/// the reading says of it.
///
/// # Errors
///
/// Where the offer answered is not the one this reading makes.
pub(super) fn to_shut_out(
    ctx: &Ctx,
    asked: &Reissuing,
    would: &DeviceShutOut,
) -> Result<Agreed, Box<Problem>> {
    let standing = crate::agreement::parted(&[
        &["device-shut-out", would.does.word(), &would.name],
        &[&would.why, &would.said],
    ]);
    agreed(ctx, asked, (standing, &OFFERED_WITHOUT))
}

/// Whether what `asked` names is agreed to where the command line asked it.
pub(super) const fn at_the_terminal(ctx: &Ctx, asked: &Reissuing) -> Agreed {
    if ctx.dry_run || (asked.lost && !asked.confirm) {
        Agreed::Said(None)
    } else {
        Agreed::Yes
    }
}

/// Whether what `asked` names is agreed to, against the offer `standing`, named over `parts`.
fn agreed(
    ctx: &Ctx,
    asked: &Reissuing,
    (standing, parts): (String, &[&str]),
) -> Result<Agreed, Box<Problem>> {
    if asked.asked == AskedWhere::Terminal {
        return Ok(at_the_terminal(ctx, asked));
    }
    let now = ctx.stamp();
    let said = || Agreed::Said(Some(crate::agreement::dated(&standing, now)));
    let Some(answered) = asked.agreement.as_deref() else {
        return Ok(said());
    };
    let name = asked.name.trim();
    let (answered, read_at) = crate::agreement::undated(answered).unwrap_or((answered, now));
    let moved = crate::agreement::differs(answered, &standing, parts);
    if !moved.is_empty() {
        let since = format!("Since it was read, {} changed", moved.join(" and "));
        return Err(Box::new(offer_moved(name, &since)));
    }
    if read_at > now || now.since(read_at) > GOOD_FOR_MINUTES * MINUTE {
        let old = format!(
            "It was not read in the last {GOOD_FOR_MINUTES} minutes, and a password chosen at the \
             media server itself since is not seen here"
        );
        return Err(Box::new(offer_moved(name, &old)));
    }
    Ok(if ctx.dry_run { said() } else { Agreed::Yes })
}

/// Said where `name` was given a password after the reset was read.
pub(in crate::app::invite) fn given_since(name: &str) -> Problem {
    offer_moved(
        name,
        "Since it was read, another reset was made or a password was chosen",
    )
}

/// A reset answering a reading that no longer stands, `because` of what.
fn offer_moved(name: &str, because: &str) -> Problem {
    Problem::new(
        REISSUE_MOVED,
        format!("that reset of {name} was agreed to against a different reading of it"),
        format!(
            "{because}, so nothing was reset. Agreeing to it now would be agreeing to something \
             nobody read"
        ),
        Remedy::new("Read what the reset comes to again, and answer the offer it gives"),
    )
    .in_state(State::Guided)
}
