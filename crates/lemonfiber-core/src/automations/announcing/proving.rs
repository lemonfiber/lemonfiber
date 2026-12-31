//! Testing announce-driven grabbing: that the watcher answers, that every destination takes
//! its credential, and that a known announce line of each tracker is caught by the filter of
//! the test's own that wants it.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::release::announce;

use super::{kept, Kept, Proved};
use crate::app::needing::Needed;
use crate::app::Ctx;
use crate::automations::Came;
use crate::ports::service::{
    AnnounceDecision, AnnounceTested, Announcing as _, CredentialTaken, Failure,
};
use crate::wiring::Filler;

/// Testing a known line of a tracker, which the contract gained after its first minor.
const TESTING: Needed = Needed {
    capability: announce::CAPABILITY,
    major: announce::MAJOR,
    operation: "test_line",
};

/// Run the proof against `watcher` and keep what it came to.
pub(super) async fn prove(ctx: &Ctx, filler: &Filler, watcher: Option<&announce::Adapter>) {
    let untestable = crate::automations::untestable(filler, &TESTING);
    let came_to = match (watcher, untestable) {
        (Some(_), Some(came_to)) => came_to,
        (Some(watcher), None) => proved(watcher).await,
        (None, _) => Came::Unknown {
            why: super::unasked(filler),
        },
    }
    .withheld();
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
            }
        }
        Ok(true) => {}
    }
    let destinations = match watcher.destinations().await {
        Ok(destinations) => destinations,
        Err(failure) => return unknown(failure),
    };
    if let Some((name, why)) = destinations.iter().find_map(|one| match &one.credential {
        CredentialTaken::Refused { why } if !one.left => Some((&one.name, why)),
        CredentialTaken::Refused { .. } | CredentialTaken::Accepted => None,
    }) {
        return Came::Unproven {
            why: format!("the destination {name} refuses its credential: {why}"),
        };
    }
    let trackers: BTreeSet<String> = match watcher.channels().await {
        Ok(channels) => channels.into_iter().map(|one| one.tracker).collect(),
        Err(failure) => return unknown(failure),
    };
    if trackers.is_empty() {
        return Came::Unproven {
            why: "no tracker is set up in it yet".to_owned(),
        };
    }
    for tracker in &trackers {
        let came_to = caught(tracker, watcher.test_line(tracker).await);
        if came_to != Came::Working {
            return came_to;
        }
    }
    Came::Working
}

/// What testing a line of `tracker` came to: it held where the test's own filter caught it.
fn caught(tracker: &str, tested: Result<Option<AnnounceTested>, Failure>) -> Came {
    let why = match tested {
        Ok(Some(AnnounceTested {
            filter, decision, ..
        })) => {
            match decision {
                AnnounceDecision::Caught { filter: by } if by == filter => return Came::Working,
                AnnounceDecision::Caught { filter: by } => {
                    format!("the test line of {tracker} is caught by {by}, not by the test's own filter")
                }
                AnnounceDecision::Uncaught { filters } => format!(
                    "the test line of {tracker} is not caught: {}",
                    filters
                        .iter()
                        .map(|one| one.why.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                AnnounceDecision::Unparsed => {
                    format!("the test line of {tracker} could not be read")
                }
            }
        }
        Ok(None) => format!("it knows no announce line of {tracker} to test with"),
        Err(Failure::Unsupported { detail, .. }) => {
            format!("it cannot decide a line without grabbing it: {detail}")
        }
        Err(failure) => {
            return Came::Unknown {
                why: failure.to_string(),
            }
        }
    };
    Came::Unproven { why }
}
