//! Signing everybody out of the request service, because a device of somebody's is lost.
//!
//! The service ends no one person's sessions, only everybody's, and only while it stands
//! stopped. It is started again whatever that came to, and only a service that ended them and
//! answers again is said to have signed anybody out.

use lemonfiber_contract::capabilities::request::intake;

use crate::app::Ctx;
use crate::model::{ResetSignedOut, SignedOutHow, SignedOutOf};
use crate::ports::service::Failure;
use crate::wiring::{Filler, Fillers};

/// The minor of `request.intake` every session can be ended from.
const ENDS_SESSIONS_FROM: u32 = 4;

/// What the request service came to, `how` they stand there and that in words.
const fn came_to(how: SignedOutHow, said: String) -> ResetSignedOut {
    ResetSignedOut {
        place: SignedOutOf::RequestService,
        how,
        said,
    }
}

/// What is said where a device was not said to be lost: `served` was left as it is.
pub(super) fn left(served: &Filler) -> ResetSignedOut {
    came_to(
        SignedOutHow::StillSignedIn,
        format!(
            "A device already signed in to {} stays signed in there. If a device is lost, do \
             this again and say so.",
            served.name
        ),
    )
}

/// What is said where `filler` cannot end the sessions at `served`.
fn cannot(served: &Filler) -> ResetSignedOut {
    came_to(
        SignedOutHow::StillSignedIn,
        format!(
            "{} cannot be told to sign anybody out, so a lost device stays signed in there.",
            served.name
        ),
    )
}

/// Whether `filler` can end every session, by the contract it declares.
fn ends(filler: &Filler) -> bool {
    filler
        .declares(intake::CAPABILITY, intake::MAJOR)
        .is_some_and(|minor| minor >= ENDS_SESSIONS_FROM)
}

/// What ending every session at `served` would come to, said before it is agreed to. Whether
/// the service does it is known only once it is asked, so that is not promised.
pub(super) fn would_end(filler: &Filler, served: &Filler) -> ResetSignedOut {
    if !ends(filler) {
        return cannot(served);
    }
    came_to(
        SignedOutHow::NotKnown,
        format!(
            "{} is stopped for a moment and asked to sign everybody out. Where it does, everybody \
             in the household signs in there again. Where it cannot, a lost device stays signed \
             in there, and this says so afterwards.",
            served.name
        ),
    )
}

/// End every session at the request service `filler` answers for: stopped first where it runs,
/// and started again whatever ending them came to.
pub(super) async fn ended(ctx: &Ctx, fillers: &Fillers, filler: &Filler) -> ResetSignedOut {
    let served = fillers.fronted_by(filler).unwrap_or(filler);
    let name = &served.name;
    if !ends(filler) {
        return cannot(served);
    }
    let service = [served.id.clone()];
    let running = match crate::settings::running(ctx, &service).await {
        Ok(running) => running,
        Err(why) => {
            return came_to(
                SignedOutHow::StillSignedIn,
                format!(
                    "Nothing was done at {name}, so a lost device stays signed in there: {why}. Do this again."
                ),
            );
        }
    };
    let Some(requests) = crate::app::targets::requests_as_owner(ctx, filler).await else {
        return came_to(
            SignedOutHow::StillSignedIn,
            format!(
                "{name} could not be asked, so a lost device stays signed in there. Do this again once it answers."
            ),
        );
    };
    let stopped = if running.is_empty() {
        Ok(())
    } else {
        ctx.narrator
            .say(&format!("stopping {name} to sign everybody out of it"))
            .await;
        crate::settings::paused(ctx, &running).await
    };
    let ending = match stopped {
        Ok(()) => Some(requests.end_sessions().await),
        Err(_) => None,
    };
    let down = if running.is_empty() {
        None
    } else {
        crate::settings::resumed(ctx, &running, &running)
            .await
            .into_iter()
            .next()
            .map(|(service, why)| crate::settings::unrisen(&service, why).why())
    };
    let (how, said) = match (ending, down.is_none(), running.is_empty()) {
        (Some(Ok(())), true, false) => (
            SignedOutHow::SignedOut,
            format!("Everybody is signed out of {name} and signs in there again."),
        ),
        (Some(Ok(())), _, _) => (
            SignedOutHow::NotKnown,
            format!("Everybody signs in to {name} again once it runs."),
        ),
        (Some(Err(Failure::Unsupported { .. })), _, _) => (
            SignedOutHow::StillSignedIn,
            format!(
                "{name} does not sign anybody out when asked, so a lost device stays signed in there."
            ),
        ),
        (
            None
            | Some(Err(
                Failure::Refused { .. }
                | Failure::Disallowed { .. }
                | Failure::Unauthorised { .. }
                | Failure::Remembered { .. },
            )),
            _,
            _,
        ) => (
            SignedOutHow::StillSignedIn,
            format!(
                "Nobody could be signed out of {name}, so a lost device stays signed in there. Do this again."
            ),
        ),
        (Some(Err(Failure::Unavailable { .. })), _, _) => (
            SignedOutHow::NotKnown,
            format!("Whether everybody is signed out of {name} could not be told. Do this again."),
        ),
    };
    came_to(
        how,
        match down {
            Some(down) => format!("{said} {name}: {down}."),
            None => said,
        },
    )
}
