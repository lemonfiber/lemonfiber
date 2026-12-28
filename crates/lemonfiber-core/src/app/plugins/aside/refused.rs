//! What an update that could not keep the version it takes off, or one cut off, is refused
//! with.

use crate::app::putting_back::Reversal;
use crate::error::codes::update::{ANOTHER_RUNS, BACKUP_NOT_MADE, CAPTURE_LEFT_IT_DOWN, CUT_OFF};
use crate::error::{Problem, Remedy, State};
use crate::plugin::{Installed, Restored};

/// An update of `plugin` while another update of a plugin runs.
pub(super) fn busy(plugin: &str) -> Problem {
    Problem::new(
        ANOTHER_RUNS,
        format!("Another update of a plugin is running, so {plugin} was not updated"),
        "Nothing was changed. One update runs at a time, since each keeps the version it \
         replaces until it holds.",
        Remedy::new("Wait for it to finish, then ask again"),
    )
    .in_state(State::Guided)
}

/// `was`, which could not be kept for `why`, left installed: running again as `restored`
/// says, or named as down.
pub(in crate::app::plugins) fn unkept(
    was: &Installed,
    restored: &Restored,
    why: Problem,
) -> Problem {
    let (plugin, version) = (&was.plugin, &was.version);
    if restored.running {
        return Problem::declared(
            BACKUP_NOT_MADE,
            format!(
                "{plugin} {version} could not be kept, so it was not updated and runs as before"
            ),
        )
        .caused_by(why);
    }
    Problem::new(
        CAPTURE_LEFT_IT_DOWN,
        format!("{plugin} {version} could not be kept, and it did not start again"),
        "It was stopped so its data could be copied before the update. Nothing was updated and \
         nothing opened its data on a newer image, so there is nothing to undo.",
        Remedy::new("Start it again").with_detail("lemonfiber up"),
    )
    .or_try(Remedy::new(
        "Then fix what stopped the copy and ask for the update again",
    ))
    .caused_by(why)
}

/// The update of `was` to `to` was cut off, and `was` could not be put back for `why`.
pub(super) fn cut_off(was: &Installed, to: &Installed, why: &str) -> Problem {
    let plugin = &was.plugin;
    Problem::new(
        CUT_OFF,
        format!(
            "An update of {plugin} to {} was cut off, and {} could not be put back yet",
            to.version, was.version
        ),
        "Nothing was started. The version from before the update is kept with its data, and the \
         next command tries again.",
        Remedy::new("Fix what stands in the way, then ask again"),
    )
    .or_try(
        Remedy::new("Or take the plugin off the machine")
            .with_detail(format!("lemonfiber plugin remove {plugin}")),
    )
    .with_detail(why.to_owned())
}

/// Why `back` did not put everything back, in one line.
pub(super) fn left(back: &Reversal) -> String {
    let said: Vec<String> = back
        .left
        .iter()
        .map(|one| format!("{}: {}", one.target, one.because))
        .collect();
    said.join("; ")
}
