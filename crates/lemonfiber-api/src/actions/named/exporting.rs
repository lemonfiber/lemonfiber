//! The actions whose command writes a file of the stack's own words: a support bundle,
//! and an export of the services' log lines read by the core itself.
//!
//! An export is apart from the table that names the rest because it reads three fields
//! no other row reads and refuses two of them: a tail past what a read gathers, and a
//! severity no log line is shown with. What it selects is handed to the core, which
//! reads the lines, redacts them and names the file, so nothing a request sends is
//! written.

use lemonfiber_core::app::support::Destination;
use lemonfiber_core::app::{Command, Exporting, Gathering, Selecting, Surfacing};
use lemonfiber_core::bundle::run::{Wanted, LINES};
use lemonfiber_core::logs::Level;
use lemonfiber_core::ports::docker::LogQuery;

use crate::actions::{Arguments, Refused};

/// The action that writes a support bundle.
const BUNDLING: &str = "support";

/// The action that writes an export of the services' log lines.
const SELECTING: &str = "logs-export";

/// Whether this action is one of the two.
#[must_use]
pub(super) fn about_exporting(action: &str) -> bool {
    action == BUNDLING || action == SELECTING
}

/// The file `action` writes as the arguments ask for it, or why they ask for none.
pub(super) fn asked_for(action: &str, given: Arguments) -> Result<Command, Refused> {
    if action == BUNDLING {
        return Ok(bundled(given));
    }
    selected(given)
}

/// The bundle the arguments ask for, written where lemonfiber keeps its own files.
///
/// A browser has no filesystem in front of it and no path it could name that would
/// mean anything here, so the destination is settled rather than asked for — which
/// answers *which path*, the only web-specific question a bundle has.
fn bundled(given: Arguments) -> Command {
    let Arguments {
        write,
        logs,
        filenames,
        reveal,
        logs_of,
        confirm,
        ..
    } = given;
    Command::Support(Gathering {
        write,
        wanted: Wanted::asked(logs.unwrap_or(LINES), filenames, reveal, confirm).adding(logs_of),
        dest: Destination::Kept,
    })
}

/// The export the arguments select, or why they select none.
fn selected(given: Arguments) -> Result<Command, Refused> {
    let Arguments {
        forms,
        services,
        tail,
        severity,
        text,
        ..
    } = given;
    let tail = match tail {
        None => LogQuery::BEGIN_WITH,
        Some(count) if count <= LogQuery::AT_MOST => count,
        Some(count) => {
            return Err(Refused::Unrecognised {
                argument: count.to_string(),
                offered: format!("a number of lines no more than {}", LogQuery::AT_MOST),
            });
        }
    };
    let least = severity
        .map(|word| {
            Level::named(&word).ok_or_else(|| Refused::Unrecognised {
                argument: word,
                offered: Level::ALL.map(Level::word).join(", "),
            })
        })
        .transpose()?;
    Ok(Command::Surface(Surfacing::Export(Exporting::Selected(
        Selecting {
            forms,
            services,
            tail,
            least,
            text: text.filter(|given| !given.trim().is_empty()),
        },
    ))))
}
