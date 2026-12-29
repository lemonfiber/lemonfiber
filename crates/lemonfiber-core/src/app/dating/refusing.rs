//! What an act is refused with over data a service does not take, and how to go on.

use std::path::{Path, PathBuf};

use super::{Barred, Found};
use crate::error::codes::plugin::{DATA_CONTRADICTED, DATA_TOO_OLD, DATA_UNDATED};
use crate::error::{Problem, Remedy, State};
use crate::model::{Going, InTheWay, Moving};

/// What starting a service without its data loses.
pub(super) const LOST: &str = "its accounts and what was watched in it are lost.";

/// What starting a service without its data leaves alone.
const KEPT: &str = "The household's own files are not touched, and its old data stays where it \
                    is moved to: lemonfiber never deletes it.";

/// The refusal over `barred`, naming each of them; nothing where none is.
pub(super) fn refused(barred: &[Barred]) -> Option<Problem> {
    let first = barred.first()?;
    let code = match &first.found {
        Found::Wrote(_) => DATA_TOO_OLD,
        Found::Contradicted { .. } => DATA_CONTRADICTED,
        Found::Unsaid => DATA_UNDATED,
    };
    let said: Vec<String> = barred.iter().map(said).collect();
    let mut keeping: Vec<String> = barred.iter().filter_map(keeping).collect();
    keeping.dedup();
    let with_it = if keeping.is_empty() {
        "This version cannot take that data over.".to_owned()
    } else {
        format!("To keep the data: {}", keeping.join(" "))
    };
    let steps: Vec<String> = barred
        .iter()
        .flat_map(steps)
        .map(|step| step.command.join(" "))
        .collect();
    Some(
        Problem::new(
            code,
            said.join("; "),
            format!(
                "Nothing was changed, and what ran goes on running. {with_it} To start afresh: \
                 {LOST} {KEPT}"
            ),
            Remedy::new(
                "To start without the data, take the plugin off, move its directory away, and \
                 then run this again",
            )
            .with_detail(steps.join("\n")),
        )
        .in_state(State::Guided),
    )
}

/// `barred` as the answer of an act names it.
pub(crate) fn in_the_way(barred: &Barred) -> InTheWay {
    let (found, unknown) = match &barred.found {
        Found::Wrote(version) => (Some(version.clone()), None),
        Found::Contradicted { .. } | Found::Unsaid => (None, Some(said(barred))),
    };
    InTheWay {
        plugin: barred.plugin.clone(),
        service: barred.service.clone(),
        name: barred.name.clone(),
        found,
        unknown,
        oldest: barred.oldest.clone(),
        directory: barred.directory.display().to_string(),
        keeping: keeping(barred),
        lost: LOST.to_owned(),
        kept: KEPT.to_owned(),
        steps: steps(barred),
    }
}

/// What stands in the way, in one sentence without its full stop.
fn said(barred: &Barred) -> String {
    let Barred {
        name,
        oldest,
        directory,
        ..
    } = barred;
    let at = directory.display();
    match &barred.found {
        Found::Wrote(version) => format!(
            "The data of {name} in {at} is of version {version}, and this {name} takes data \
             from {oldest} on"
        ),
        Found::Contradicted { noted, standing } => format!(
            "The data of {name} in {at} is of {noted} by what lemonfiber wrote down and of \
             {standing} by the container that stands on it, and {name} is not running to say \
             which"
        ),
        Found::Unsaid => {
            format!("Which version of {name} wrote its data in {at} cannot be told")
        }
    }
}

/// How to go on with the data, where there is a way.
fn keeping(barred: &Barred) -> Option<String> {
    let Barred { name, oldest, .. } = barred;
    match &barred.found {
        Found::Wrote(_) if barred.ours => None,
        Found::Wrote(_) => Some(format!(
            "make a copy of it, update that {name} where it is now to {oldest} or later, and \
             run this again."
        )),
        Found::Contradicted { .. } | Found::Unsaid => Some(format!(
            "start {name} as it is now, so it can say its version, and run this again."
        )),
    }
}

/// What to run to start without the data: the plugin off, which leaves its data, and the
/// directory out of the way under a name that is not there yet.
fn steps(barred: &Barred) -> Vec<Going> {
    let from = barred.directory.display().to_string();
    let to = free(&barred.directory).display().to_string();
    let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect();
    vec![
        Going {
            said: format!("Take {} off, which leaves its data", barred.name),
            command: words(&["lemonfiber", "plugin", "remove", &barred.plugin]),
            moves: None,
        },
        Going {
            said: "Move its data out of the way".to_owned(),
            command: words(&["mv", &from, &to]),
            moves: Some(Moving { from, to }),
        },
    ]
}

/// A name beside `directory` that nothing has yet.
fn free(directory: &Path) -> PathBuf {
    let named = |ending: String| {
        let mut name = directory.as_os_str().to_owned();
        name.push(ending);
        PathBuf::from(name)
    };
    let first = named(".before".to_owned());
    std::iter::once(first.clone())
        .chain((2..=u16::MAX).map(|at| named(format!(".before-{at}"))))
        .find(|at| at.symlink_metadata().is_err())
        .unwrap_or(first)
}
