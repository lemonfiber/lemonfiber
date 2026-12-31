//! Waiting for the media server to show what it was told to look for.
//!
//! A media server answers that it will look before it has looked, so a title filed a
//! moment ago is asked for again until it is there or the wait is over.

use std::time::Duration;

use lemonfiber_words::wait;
use tokio::time::Instant;

use super::walk::Walk;
use crate::ports::media::TitleKind;
use crate::ports::service::Library;
use crate::walkthrough::{Line, Reason, Step, Stopped};

/// How often the media server is asked again, and the least its first answer is waited for.
const AGAIN: Duration = Duration::from_secs(5);

/// How long its first answer may take before the wait for it is said.
const AT_ONCE: Duration = Duration::from_secs(1);

/// The longest it is waited for.
const LONGEST: Duration = Duration::from_secs(120);

/// What looking for something at the media server came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shown {
    /// It is there.
    There,
    /// The server answered that it is not there, for this long.
    Absent(Duration),
    /// The server did not answer whether it is there, for this long.
    Unanswered(Duration),
}

impl Shown {
    /// The stop it comes to, where it is one.
    pub(super) fn stop(self) -> Option<Stopped> {
        match self {
            Self::There => None,
            Self::Absent(waited) => Some(Stopped::after(Reason::NotVisible, waited)),
            Self::Unanswered(waited) => Some(Stopped::after(Reason::Unanswered, waited)),
        }
    }
}

/// Whether `server` shows anything matching `term`, of any of `kinds`, by the time the
/// operator's patience or [`LONGEST`] is over, whichever comes first, saying that it is
/// waited for where it does not show it at once, or does not answer at once.
pub(super) async fn shown(
    walk: &mut Walk<'_>,
    server: &dyn Library,
    kinds: &[TitleKind],
    term: &str,
) -> Shown {
    let within = walk.ctx.patience.min(LONGEST);
    let began = Instant::now();
    let deadline = began + within;
    let least = within.max(AGAIN);
    let mut until = began + least;
    let mut answered = None;
    loop {
        let mut look = std::pin::pin!(holds(server, kinds, term));
        let first = tokio::time::timeout_at(until.min(began + AT_ONCE), &mut look).await;
        let looked = if let Ok(held) = first {
            Ok(held)
        } else {
            walk.say_if_new(waiting(least));
            tokio::time::timeout_at(until, look).await
        };
        answered = looked.unwrap_or(answered);
        if answered == Some(true) {
            return Shown::There;
        }
        if kinds.is_empty() || Instant::now() >= deadline {
            let waited = began.elapsed();
            return match answered {
                None => Shown::Unanswered(waited),
                Some(_) => Shown::Absent(waited),
            };
        }
        walk.say_if_new(waiting(least));
        until = deadline;
        tokio::time::sleep_until(deadline.min(Instant::now() + AGAIN)).await;
    }
}

/// That the media server is waited for, for `within` at most.
fn waiting(within: Duration) -> Line {
    Line::saying(
        Step::Scanning,
        format!(
            "waiting up to {} for the media server to show it; leaving now undoes nothing",
            wait::spell_out(within)
        ),
    )
}

/// Whether `server` holds anything matching `term`, of any of `kinds`: nothing where it holds
/// none it answered about and did not answer about one.
async fn holds(server: &dyn Library, kinds: &[TitleKind], term: &str) -> Option<bool> {
    let mut held = Some(false);
    for kind in kinds {
        match server.has_item(*kind, term).await {
            Ok(true) => return Some(true),
            Ok(false) => {}
            Err(_) => held = None,
        }
    }
    held
}

#[cfg(test)]
mod tests;
