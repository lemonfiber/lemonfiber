//! An export of the services' log lines, read by the core itself.
//!
//! Apart from the table that names the rest because it reads three fields no other row
//! reads and refuses two of them: a tail past what a read gathers, and a severity no log
//! line is shown with. What it selects is handed to the core, which reads the lines,
//! redacts them and names the file, so nothing a request sends is written.

use lemonfiber_core::app::{Command, Exporting, Selecting, Surfacing};
use lemonfiber_core::logs::Level;
use lemonfiber_core::ports::docker::LogQuery;

use crate::actions::{Arguments, Refused};

/// The action this file answers.
const ADDRESSED: &str = "logs-export";

/// Whether this action is the one.
#[must_use]
pub(super) fn about_exporting(action: &str) -> bool {
    action == ADDRESSED
}

/// The export the arguments select, or why they select none.
pub(super) fn asked_for(given: Arguments) -> Result<Command, Refused> {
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
