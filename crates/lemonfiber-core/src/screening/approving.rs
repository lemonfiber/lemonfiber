//! A member's approval of the code another device's own app shows, for their own account
//! alone.
//!
//! The code goes to the media server and nowhere else: nothing here keeps, logs or
//! journals it, and nothing answers a token or a session, which the server hands the
//! device itself. Each member may ask as often as the sign-in code settings let a source
//! ask for codes, and every approval is journaled naming the member.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use super::{member, refused, server, unanswered, Ctx};
use crate::config::store;
use crate::error::codes::play::{CANNOT_APPROVE, CODE_NOT_APPROVED, TOO_MANY_APPROVALS};
use crate::error::Problem;
use crate::journal::{Change, Kind};
use crate::model::ApprovalReport;
use crate::ports::service::Failure;
use crate::sign_in_codes::{Asks, Limits};

/// The operation every approval is journaled under.
pub(crate) const OPERATION: &str = "device-approve";

/// What a server's words say in place of the code a member typed.
const CODE_UNSAID: &str = "(the code, not shown)";

/// The most characters a code a device shows has.
const CODE_LONGEST: usize = 32;

/// The codes each member asked to approve within the period, held in memory alone.
#[derive(Default)]
pub(crate) struct Approvals {
    /// Behind a lock, so two asks at once are both counted.
    asked: Mutex<Asks<String>>,
}

impl Approvals {
    /// Count an ask by the member `id` at `now`, or say how long they must wait: past the
    /// codes `limits` lets one source ask for in a period.
    ///
    /// # Errors
    ///
    /// How long the member must wait.
    pub(crate) fn asking(
        &self,
        id: &str,
        limits: &Limits,
        now: SystemTime,
    ) -> Result<(), Duration> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .asking(id.to_owned(), limits.per_period, limits.period, now)
    }
}

/// Approve the code `code` another device shows for the account of the member `named`.
///
/// # Errors
///
/// A [`Problem`] where there is no server, the member is not in the household, they have
/// asked as often as they may for now, the server approved no device with the code, it
/// cannot approve a code another device shows, or it does not answer; and where the
/// journal cannot be written once the device was approved.
pub(super) async fn approved(
    ctx: &Ctx,
    named: &str,
    code: &str,
) -> Result<ApprovalReport, Box<Problem>> {
    let server = server(ctx).await?;
    let member = member(server.identity.as_ref(), named).await?;
    if ctx.dry_run {
        return Ok(ApprovalReport {
            approved: false,
            rehearsed: true,
        });
    }
    ctx.admitting
        .approvals
        .asking(
            &member.id,
            &crate::sign_in_codes::limits(ctx),
            ctx.seams.clock.now(),
        )
        .map_err(too_many)?;
    if !a_code(code) {
        return Err(unapproved());
    }
    match server.serve.approve_code(&member.id, code).await {
        Ok(true) => {}
        Ok(false) => return Err(unapproved()),
        Err(Failure::Unsupported { .. }) => {
            return Err(refused(
                CANNOT_APPROVE,
                "The media server cannot let a device in with a code",
            ))
        }
        Err(failure) => return Err(failed_unsaying(&failure, code)),
    }
    journaled(ctx, &member.id, &member.name)?;
    Ok(ApprovalReport {
        approved: true,
        rehearsed: false,
    })
}

/// Whether `code` is shaped like a code a device shows: one to [`CODE_LONGEST`] letters
/// and digits.
///
/// Held to that before it goes anywhere near the media server, where it is written into
/// an address.
#[must_use]
fn a_code(code: &str) -> bool {
    (1..=CODE_LONGEST).contains(&code.len()) && code.chars().all(|one| one.is_ascii_alphanumeric())
}

/// Journal that a device was let in on the account of the member `id`, known as `name`.
///
/// # Errors
///
/// A [`Problem`] saying the device was let in and the journal does not hold it, where it
/// cannot be written.
fn journaled(ctx: &Ctx, id: &str, name: &str) -> Result<(), Box<Problem>> {
    let change = Change {
        at: ctx.stamp(),
        operation: OPERATION.to_owned(),
        target: id.to_owned(),
        kind: Kind::DeviceApproved {
            member: name.to_owned(),
        },
    };
    crate::app::targets::layout(ctx)
        .map_or(Err(store::Failure::Nowhere), |paths| {
            crate::app::recover::journalled(&paths.journal(), &[change])
        })
        .map_err(|failure| {
            Box::new(crate::app::recover::unrecorded(
                "Letting the device in",
                &failure,
            ))
        })
}

/// The refusal for a server whose answer to `code` was `failure`, carrying what it said
/// for the operator with the code withheld.
fn failed_unsaying(failure: &Failure, code: &str) -> Box<Problem> {
    Box::new((*unanswered()).with_detail(unsaid(&failure.to_string(), code)))
}

/// `words` with every spelling of `code` in any letter case withheld.
fn unsaid(words: &str, code: &str) -> String {
    let sought = code.to_ascii_lowercase();
    let lowered = words.to_ascii_lowercase();
    let mut kept = String::with_capacity(words.len());
    let mut from = 0;
    for (at, _) in lowered.match_indices(&sought) {
        if at < from {
            continue;
        }
        kept.push_str(words.get(from..at).unwrap_or_default());
        kept.push_str(CODE_UNSAID);
        from = at + sought.len();
    }
    kept.push_str(words.get(from..).unwrap_or_default());
    kept
}

/// The refusal for a code that let no device in, whichever reason it was.
fn unapproved() -> Box<Problem> {
    refused(CODE_NOT_APPROVED, "That code let no device in")
}

/// The refusal for a member who asked as often as they may, waiting `left`.
fn too_many(left: Duration) -> Box<Problem> {
    let seconds = left.as_secs().max(1);
    Box::new(
        (*refused(
            TOO_MANY_APPROVALS,
            &format!("Too many codes were tried. Try again in {seconds} seconds."),
        ))
        .waiting(left),
    )
}

#[cfg(test)]
mod tests;
