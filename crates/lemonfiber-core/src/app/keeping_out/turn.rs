//! One change at a time of the keys lemonfiber makes at the media server and of what the
//! stream guard enforces.
//!
//! The guard is handed an envelope whole, so two runs that each read it, change it and hand
//! it over would lose what one of them added. Whoever makes a key holds the turn from before
//! it is made until it is handed over, and whoever hands over an envelope from before the
//! guard and the media servers are read until the guard answers it.

use std::time::Duration;

use crate::app::Ctx;
use crate::config::held::{taken_elsewhere, Hold};
use crate::config::paths::RUN_LOCKS;

/// What the lock is called among those of the scheduled services, each of which ends in
/// `.lock`.
const LOCK: &str = "media-server-keys.turn";

/// How often a run waiting for its turn looks again, and how often it does before it stops.
const AGAIN: Duration = Duration::from_millis(250);
const LOOKS: u32 = 1200;

/// How many times it may find the turn neither taken nor to be had, as it does where another
/// run lets go of it in between, before the lock is taken for one that cannot be written.
const UNHELD: u32 = 8;

/// The turn, held until this is dropped.
#[derive(Debug)]
pub(crate) struct Turn {
    _held: Option<Hold>,
}

/// The turn, once nobody else holds it. A rehearsal changes nothing and takes none, and
/// neither does a machine with no configuration.
///
/// # Errors
///
/// Where another run held it all the while, or the lock cannot be written.
pub(crate) async fn turn(ctx: &Ctx) -> Result<Turn, String> {
    let env = ctx.settings.env_file.as_deref();
    let configured =
        env.filter(|env| !ctx.dry_run && env.parent().is_some_and(std::path::Path::is_dir));
    let Some(env) = configured else {
        return Ok(Turn { _held: None });
    };
    let at = env.with_file_name(RUN_LOCKS).join(LOCK);
    let mut unheld = 0;
    for _ in 0..LOOKS {
        let held = Hold::tried(&at);
        if held.is_some() {
            return Ok(Turn { _held: held });
        }
        if !taken_elsewhere(&at) {
            unheld += 1;
        }
        if unheld > UNHELD {
            return Err(format!(
                "{}, which keeps two runs from changing the media server's keys at once, cannot \
                 be written",
                at.display()
            ));
        }
        tokio::time::sleep(AGAIN).await;
    }
    Err(format!(
        "another run of lemonfiber has been changing the media server's keys for {} minutes",
        AGAIN.saturating_mul(LOOKS).as_secs() / 60
    ))
}

#[cfg(test)]
mod tests;
