//! Waiting for the media server to show what it was told to look for.
//!
//! A media server answers that it will look before it has looked, so a title filed a
//! moment ago is asked for again until it is there or the wait is over.

use std::time::Duration;

use lemonfiber_words::wait;

use super::walk::Walk;
use crate::ports::media::TitleKind;
use crate::ports::service::Library;
use crate::walkthrough::{Line, Step};

/// How often the media server is asked again.
const AGAIN: Duration = Duration::from_secs(5);

/// The longest it is waited for.
const LONGEST: Duration = Duration::from_secs(120);

/// Whether `server` shows anything matching `term`, of any of `kinds`, by the time the
/// operator's patience or [`LONGEST`] is over, whichever comes first, saying that it is
/// waited for where it does not show it at once.
pub(super) async fn shown(
    walk: &mut Walk<'_>,
    server: &dyn Library,
    kinds: &[TitleKind],
    term: &str,
) -> bool {
    let within = walk.ctx.patience.min(LONGEST);
    let deadline = walk.ctx.seams.clock.now() + within;
    loop {
        if holds(server, kinds, term).await {
            return true;
        }
        if kinds.is_empty() || walk.ctx.seams.clock.now() >= deadline {
            return false;
        }
        walk.say_if_new(waiting(within));
        tokio::time::sleep(AGAIN).await;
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

/// Whether `server` holds anything matching `term`, of any of `kinds`, one it cannot be
/// asked about answered as not held.
async fn holds(server: &dyn Library, kinds: &[TitleKind], term: &str) -> bool {
    for kind in kinds {
        if server.has_item(*kind, term).await.unwrap_or(false) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests;
