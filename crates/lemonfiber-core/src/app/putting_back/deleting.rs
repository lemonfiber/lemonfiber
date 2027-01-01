//! The files an undo deletes: what is said of them before it, the yes it takes, and what
//! became of them.
//!
//! Undoing a member's ask removes the title from its curator with every file held for it,
//! whatever brought each file there. The curator says where those files are and this machine
//! counts them. What would go is named by an offer, and nothing is put back until that offer
//! is answered, somebody present agrees, or the run was told to go ahead before it was read.
//! Afterwards the same places are counted again, so what is said to be gone was looked for.

use std::path::PathBuf;

use lunarlight_problem::plural::s;

use super::refused::{unagreed, went_on};
use crate::agreement::over;
use crate::app::Ctx;
use crate::bytes::humanize;
use crate::collected::Unit;
use crate::collected::run::{every, held_at};
use crate::error::Problem;
use crate::journal::{Action, Undo};
use crate::patience::DELETION;

mod disk;

/// What every file held for a title means, said wherever files are about to go.
pub const EVERYTHING: &str =
    "Every file held for it goes, whatever brought it there, and not only what the ask brought.";

/// Why files are not counted where their curator did not say where they are.
const UNSAID: &str = "its curator did not say where they are";

/// How long lemonfiber looks for what became of the files before it says it is not known.
const LOOKING: std::time::Duration = std::time::Duration::from_secs(30);

/// What the operator said to the files an undo deletes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Agreed {
    /// Nothing yet: whoever is present is asked, and where nobody is the undo is refused.
    Unasked,
    /// Yes, before anything was read.
    Standing,
    /// Yes, to what the offer of this name said.
    Offer(String),
}

/// One title whose files putting a run back deletes.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[schemars(rename = "UndoDeleting")]
pub struct Deleting {
    /// The curator asked to delete them.
    pub target: String,
    /// What the title is.
    pub unit: Unit,
    /// What it is called.
    pub title: String,
    /// The curator's reference for it.
    pub reference: String,
    /// How many files stood for it before, or null where that is not known.
    pub files: Option<u64>,
    /// How large they were together, in bytes, or null where that is not known.
    pub bytes: Option<u64>,
    /// Why there is no number of files; left out where there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncounted: Option<String>,
    /// What became of them, once the curator was asked; left out before that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub became: Option<Became>,
    /// Where they are on this machine.
    #[serde(skip)]
    pub at: Vec<PathBuf>,
}

/// What became of the files a curator was asked to delete.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
#[schemars(rename = "UndoDeleted")]
pub enum Became {
    /// None stands where they were.
    Gone,
    /// Some still stand where they were.
    Kept {
        /// How many.
        files: u64,
        /// How large they are together, in bytes.
        bytes: u64,
    },
    /// Whether they are gone could not be read.
    Unread {
        /// Why not.
        why: String,
    },
}

impl Deleting {
    /// The title and what would go with it, as one line an operator reads.
    #[must_use]
    pub fn said(&self) -> String {
        format!("{}: {}", self.named(), self.held())
    }

    /// What became of the title's files, as one line an operator reads.
    #[must_use]
    pub fn outcome(&self) -> String {
        let (named, target) = (self.named(), &self.target);
        match &self.became {
            None => format!("{named}: {target} was not asked to delete anything"),
            Some(Became::Gone) => format!("{named}: {}, and gone", self.held()),
            Some(Became::Kept { files, bytes }) => format!(
                "{named}: {} still there {} seconds after {target} was asked to delete them",
                sized(*files, *bytes),
                DELETION.longest().as_secs()
            ),
            Some(Became::Unread { why }) => format!(
                "{named}: {target} was asked to delete every file held for it, and whether \
                 they are gone is not known, since {why}"
            ),
        }
    }

    fn named(&self) -> String {
        format!("the {} {}", self.unit.noun(), self.title)
    }

    fn held(&self) -> String {
        match (self.files, self.bytes) {
            (Some(files), Some(bytes)) => sized(files, bytes),
            _ => format!(
                "an unknown number of files, since {}",
                self.uncounted.as_deref().unwrap_or(disk::UNREADABLE)
            ),
        }
    }
}

/// `files` and their size, in words.
fn sized(files: u64, bytes: u64) -> String {
    let ending = s(usize::try_from(files).unwrap_or(usize::MAX));
    format!("{files} file{ending}, {}", humanize(bytes))
}

/// Every title whose files `undos` delete, each with what stands of it now. One nothing is
/// held for is none of them.
pub(super) async fn read(ctx: &Ctx, undos: &[Undo]) -> Vec<Deleting> {
    let mut deleting = Vec::new();
    for undo in undos {
        let Action::Unask {
            unit,
            reference,
            kept,
            whole: true,
        } = &undo.action
        else {
            continue;
        };
        let held = held_at(ctx, &undo.target, *unit, reference).await;
        if held.as_ref().is_some_and(Vec::is_empty) {
            continue;
        }
        let title = every(ctx)
            .into_iter()
            .find(|ask| ask.named().to_string() == *kept)
            .map_or_else(|| reference.clone(), |ask| ask.name);
        let (at, counted) = counted(ctx, held).await;
        let (files, bytes, uncounted) = match counted {
            Ok((files, bytes)) => (Some(files), Some(bytes), None),
            Err(why) => (None, None, Some(why.to_owned())),
        };
        deleting.push(Deleting {
            target: undo.target.clone(),
            unit: *unit,
            title,
            reference: reference.clone(),
            files,
            bytes,
            uncounted,
            became: None,
            at,
        });
    }
    deleting
}

/// Where the paths a curator said it holds are here, and how many files stand there with how
/// many bytes, or why that is not known.
async fn counted(
    ctx: &Ctx,
    held: Option<Vec<String>>,
) -> (Vec<PathBuf>, Result<(u64, u64), &'static str>) {
    let Some(held) = held else {
        return (Vec::new(), Err(UNSAID));
    };
    let at = match disk::here(ctx, &held).await {
        Ok(at) => at,
        Err(why) => return (Vec::new(), Err(why)),
    };
    let counted = match disk::standing(ctx, &at).await {
        Err(why) => Err(why),
        Ok(tally) if tally.files == 0 => Err(disk::UNFOUND),
        Ok(tally) => Ok((tally.files as u64, tally.logical)),
    };
    (at, counted)
}

/// `deleting`, each title of which `asked` its curator was asked to remove said with what
/// became of its files.
pub(super) async fn settled(ctx: &Ctx, deleting: Vec<Deleting>, asked: &[Undo]) -> Vec<Deleting> {
    let mut settled = Vec::new();
    for mut one in deleting {
        let removed = asked.iter().any(|undo| {
            undo.target == one.target
                && matches!(&undo.action, Action::Unask { unit, reference, .. }
                    if *unit == one.unit && *reference == one.reference)
        });
        if removed {
            one.became = Some(became(ctx, &one).await);
        }
        settled.push(one);
    }
    settled
}

/// What became of the files of `one`, given time to go.
async fn became(ctx: &Ctx, one: &Deleting) -> Became {
    if let Some(why) = &one.uncounted {
        return Became::Unread { why: why.clone() };
    }
    let looking = DELETION.until(
        || disk::standing(ctx, &one.at),
        |stands| stands.is_err() || stands.is_ok_and(|tally| tally.files == 0),
    );
    match tokio::time::timeout(LOOKING, looking)
        .await
        .unwrap_or(Err(disk::TOO_MUCH))
    {
        Err(why) => Became::Unread {
            why: why.to_owned(),
        },
        Ok(tally) if tally.files == 0 => Became::Gone,
        Ok(tally) => Became::Kept {
            files: tally.files as u64,
            bytes: tally.logical,
        },
    }
}

/// The name of the offer to put back the run `at` with the files `deleting` holds, or none
/// where it deletes nothing.
pub(super) fn offer(at: &str, deleting: &[Deleting]) -> Option<String> {
    if deleting.is_empty() {
        return None;
    }
    let mut words = vec![at.to_owned()];
    for one in deleting {
        words.extend([one.target.clone(), one.reference.clone(), one.said()]);
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    Some(over(&words))
}

/// Nothing where the run `at` deletes no file or its files were `agreed` to.
///
/// # Errors
///
/// Where nobody said yes, and where the offer answered is not the one that stands now.
pub(super) fn allowed(
    ctx: &Ctx,
    at: &str,
    agreed: &Agreed,
    deleting: &[Deleting],
) -> Result<(), Box<Problem>> {
    let Some(stands) = offer(at, deleting) else {
        return Ok(());
    };
    match agreed {
        Agreed::Standing => Ok(()),
        Agreed::Offer(answered) if *answered == stands => Ok(()),
        Agreed::Offer(answered) => Err(Box::new(went_on(at, answered, &stands, deleting))),
        Agreed::Unasked if ctx.asking.present() && consented(ctx, deleting) => Ok(()),
        Agreed::Unasked => Err(Box::new(unagreed(at, deleting))),
    }
}

/// Whether whoever is present says yes to the files `deleting` holds.
fn consented(ctx: &Ctx, deleting: &[Deleting]) -> bool {
    let answer = ctx.asking.ask(&format!(
        "This deletes files:\n{}\n  {EVERYTHING}\nDelete them and put this back? [y/N]:",
        listed(deleting)
    ));
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

/// Every title `deleting` holds, a line each.
pub(super) fn listed(deleting: &[Deleting]) -> String {
    deleting
        .iter()
        .map(|one| format!("  {}.", one.said()))
        .collect::<Vec<String>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
