//! Proving announce-driven grabbing from the watcher's own answers: that it answers, that
//! every destination takes its credential, and that the line a filter last matched,
//! replayed, is caught by that filter again.

use lemonfiber_contract::capabilities::release::announce;

use super::{Kept, Proved, decided, kept};
use crate::app::Ctx;
use crate::automations::Came;
use crate::model::Replayed;
use crate::ports::service::{AnnounceReplay, Announcing as _, CredentialTaken};
use crate::wiring::Filler;

/// Run the proof against `watcher` and keep what it came to.
pub(super) async fn prove(ctx: &Ctx, filler: &Filler, watcher: Option<&announce::Adapter>) {
    let came_to = match watcher {
        Some(watcher) => proved(watcher).await,
        None => Came::Unknown {
            why: super::unasked(filler),
        },
    };
    let checked = ctx.seconds();
    kept::amend_beside(
        ctx,
        crate::config::paths::ANNOUNCE,
        move |kept: &mut Kept| {
            kept.proved = Some(Proved { checked, came_to });
        },
    );
}

/// What the proof came to against `watcher`.
async fn proved(watcher: &announce::Adapter) -> Came {
    let unknown = |failure: crate::ports::service::Failure| Came::Unknown {
        why: failure.to_string(),
    };
    match watcher.0.ready().await {
        Err(failure) => return unknown(failure),
        Ok(false) => {
            return Came::Unproven {
                why: "it does not answer ready".to_owned(),
            };
        }
        Ok(true) => {}
    }
    let destinations = match watcher.destinations().await {
        Ok(destinations) => destinations,
        Err(failure) => return unknown(failure),
    };
    if let Some((name, why)) = destinations.iter().find_map(|one| match &one.credential {
        CredentialTaken::Refused { why } => Some((&one.name, why)),
        CredentialTaken::Accepted => None,
    }) {
        return Came::Unproven {
            why: format!("the destination {name} refuses its credential: {why}"),
        };
    }
    let last = match watcher.last_matched().await {
        Ok(Some(last)) => last,
        Ok(None) => {
            return Came::Unproven {
                why: "no filter has matched a line yet".to_owned(),
            };
        }
        Err(failure) => return unknown(failure),
    };
    let replay = AnnounceReplay {
        line: last.line,
        tracker: last.tracker,
        filter: None,
    };
    match decided(watcher.replay(&replay).await) {
        Replayed::Caught { filter } if filter == last.filter => Came::Working,
        Replayed::Caught { filter } => Came::Unproven {
            why: format!(
                "the line {} matched is caught by {filter} when replayed",
                last.filter
            ),
        },
        Replayed::Uncaught { .. } | Replayed::Unparsed => Came::Unproven {
            why: format!(
                "the line {} matched is caught by no filter when replayed",
                last.filter
            ),
        },
        Replayed::Unsupported { why } => Came::Unproven {
            why: format!("it cannot decide a line without grabbing it: {why}"),
        },
        Replayed::Unanswered { why } => Came::Unknown { why },
    }
}
