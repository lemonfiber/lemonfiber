//! Whether a reset is agreed to, and by what.
//!
//! The command line holds its question open itself. Over the web API what was read and the
//! answer to it are two requests, so the reading names itself and nothing but that name is a
//! yes: somebody who only asks what a reset comes to never takes a password off.

use super::AskedWhere;
use crate::app::{Ctx, Reissuing};
use crate::error::codes::reissue::REISSUE_MOVED;
use crate::error::{Problem, Remedy, State};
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

/// What may be done now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Agreed {
    /// It is agreed to.
    Yes,
    /// Only what it comes to is to be said, with the offer that agrees to it, where one does.
    Said(Option<String>),
}

/// Whether the reset `asked` of `member`, which signs its person out as `places` say, is agreed
/// to.
///
/// # Errors
///
/// Where the offer answered is not the one this reading makes.
pub(super) fn to_reset(
    ctx: &Ctx,
    asked: &Reissuing,
    member: &Member,
    places: &[ResetSignedOut],
) -> Result<Agreed, Box<Problem>> {
    let word = |is_so: bool| if is_so { "yes" } else { "no" };
    let account = [
        member.id.as_str(),
        &member.name,
        word(member.claimed),
        word(member.access.disabled),
    ];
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
    let Some(answered) = asked.agreement.as_deref() else {
        return Ok(Agreed::Said(Some(standing)));
    };
    let moved = crate::agreement::differs(answered, &standing, parts);
    if !moved.is_empty() {
        return Err(Box::new(offer_moved(asked.name.trim(), &moved)));
    }
    Ok(if ctx.dry_run {
        Agreed::Said(Some(standing))
    } else {
        Agreed::Yes
    })
}

/// A reset answering a reading that has since moved.
fn offer_moved(name: &str, moved: &[&str]) -> Problem {
    Problem::new(
        REISSUE_MOVED,
        format!("that reset of {name} was agreed to against a different reading of it"),
        format!(
            "Since it was read, {} changed, so nothing was reset. Agreeing to it now would be \
             agreeing to something nobody read",
            moved.join(" and ")
        ),
        Remedy::new("Read what the reset comes to again, and answer the offer it gives"),
    )
    .in_state(State::Guided)
}
