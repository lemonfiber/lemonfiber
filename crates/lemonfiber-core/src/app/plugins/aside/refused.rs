//! What an update that could not keep the version it takes off, or one cut off, is refused
//! with, and what is said of one cut off.

use std::path::Path;

use crate::app::putting_back::Reversal;
use crate::error::codes::update::{BACKUP_NOT_MADE, CAPTURE_LEFT_IT_DOWN, CUT_OFF};
use crate::error::{Problem, Remedy};
use crate::plugin::{Installed, Restored, told_apart};

/// `was`, which could not be kept for `why`, left installed: running again as `restored`
/// says, or named as down.
pub(in crate::app::plugins) fn unkept(
    was: &Installed,
    restored: &Restored,
    why: Problem,
) -> Problem {
    let (plugin, version) = (&was.plugin, &restored.version);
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
    let (plugin, (kept, brought)) = (&was.plugin, told_apart(was, to));
    Problem::new(
        CUT_OFF,
        format!(
            "An update of {plugin} to {brought} was cut off, and {kept} could not be put back yet"
        ),
        "Nothing was started. The version from before the update is kept with its data, and the \
         next command tries again.",
        Remedy::new("Fix what stands in the way, then ask again"),
    )
    .or_try(
        Remedy::new(format!(
            "Or take the plugin off the machine. {kept} with its data is then moved out of the way, \
             not deleted, and what is in {plugin}'s directory now stays there: it may be older, \
             and installing {plugin} again starts on it"
        ))
        .with_detail(format!("lemonfiber plugin remove {plugin}")),
    )
    .or_try(whole())
    .with_detail(why.to_owned())
}

/// The update of `aside` was cut off, and the record at `record`, which says which of its
/// versions is on, is gone or empty: what was kept stays at `kept`.
pub(super) fn unrecorded(aside: &super::Aside, (record, kept): (&Path, &Path)) -> Problem {
    let (plugin, (was, _)) = (&aside.was.plugin, aside.versions());
    let (record, kept) = (record.display(), kept.display());
    Problem::new(
        CUT_OFF,
        format!(
            "An update of {plugin} was cut off, and the record of what is installed is gone or \
             empty"
        ),
        format!(
            "Nothing was started. That record is {record}, and without it lemonfiber cannot tell \
             which version of {plugin} is on. {was} is kept with its data from before the update \
             in {kept}. Stopping, a backup and uninstalling still go ahead."
        ),
        Remedy::new(format!(
            "Put {record} back from a copy of it, then ask again"
        )),
    )
    .or_try(whole())
    .or_try(Remedy::new(format!(
        "Or, where no copy is left, move {kept} somewhere safe and install your plugins again; \
         {plugin}'s data is in it, under state"
    )))
}

/// The update of `was` to `to` was cut off once the record named `to`, and what is left of it
/// could not be done for `why`.
pub(super) fn unfinished(was: &Installed, to: &Installed, why: Problem) -> Problem {
    let (kept, brought) = told_apart(was, to);
    Problem::new(
        CUT_OFF,
        format!(
            "An update of {} from {kept} to {brought} was cut off, and could not be finished yet",
            was.plugin
        ),
        "Nothing was started. The version the update brought is installed, and the next command \
         tries to finish it again.",
        Remedy::new("Fix what stands in the way, then ask again"),
    )
    .or_try(whole())
    .with_detail(why.detail.unwrap_or(why.summary))
}

/// An update of `plugin` while one cut off before it still keeps the version it took off.
pub(super) fn unsettled(plugin: &str) -> Problem {
    Problem::new(
        CUT_OFF,
        format!("An earlier update of {plugin} was cut off, and is not settled yet"),
        "Nothing was changed. The version from before that update is kept with its data, and the \
         next command puts it back or says what stands in the way.",
        Remedy::new("Ask again"),
    )
    .or_try(whole())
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

/// The way on that leaves an update that was cut off behind.
fn whole() -> Remedy {
    Remedy::new("Or restore a whole backup, which leaves that update behind")
        .with_detail("lemonfiber restore")
}

/// What an update of `plugin` that was cut off kept, at `at`, could not be moved out of the way
/// for `why` once a whole backup was back.
pub(super) fn unmoved(plugin: &str, at: &Path, why: &std::io::Error) -> Problem {
    let at = at.display();
    Problem::new(
        CUT_OFF,
        format!("The backup is back, and what an update of {plugin} kept could not be moved away"),
        format!(
            "That update was cut off before the restore. What it kept is still in {at}, and the \
             next command would put it over the data just restored."
        ),
        Remedy::new(format!("Move {at} somewhere else before anything else")),
    )
    .with_detail(why.to_string())
}

/// What is said of an update of `plugin` that was cut off before it changed anything of it.
pub(super) fn unbegun(plugin: &str) -> String {
    format!(
        "an update of {plugin} was cut off before it changed anything: its version is the one \
         it was, and what the update stopped of it stays down until lemonfiber up starts it"
    )
}

/// What a backup made while `aside`'s update stands half-way says of it.
pub(super) fn half_way(aside: &super::Aside) -> String {
    let (plugin, (was, to)) = (&aside.was.plugin, aside.versions());
    format!(
        "an update of {plugin} from {was} to {to} was cut off, and this backup holds its data as \
         it stands: lemonfiber up puts {was} back with its data from before the update, or says \
         what stands in the way"
    )
}
