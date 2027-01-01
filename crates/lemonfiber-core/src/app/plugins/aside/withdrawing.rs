//! Who was removed from the household since a version was kept, noted with that version, so
//! its data coming back does not bring them back.
//!
//! A version kept holds a mark for as long as every removal since could be noted with it.
//! Where one could not be, the mark is taken away, which a full disk does not stand in the
//! way of.

use std::path::Path;

use crate::app::{Ctx, record};
use crate::config::store::{self, Failure};
use crate::error::Problem;

use super::{ABOUT, Aside, returning};

/// The mark of a version kept with which every removal since could be noted.
const NOTED: &str = "noted";

/// Mark the version kept at `at`, with which nobody was noted yet.
///
/// # Errors
///
/// Where the mark could not be written.
pub(super) fn begun(at: &Path) -> Result<(), Failure> {
    store::write(&at.join(NOTED), "")
}

/// Whether everybody removed since the version at `at` was kept is noted with it.
pub(in crate::app::plugins) fn is_noted(at: &Path) -> bool {
    at.join(NOTED).is_file()
}

/// Note in each version kept that holds the household's accounts that the member known as
/// `id` is removed: of each they could not be noted with, what that means for undoing its
/// update.
pub(crate) fn withdrawn(ctx: &Ctx, id: &str) -> Vec<String> {
    changed(ctx, |aside| {
        let id = id.to_owned();
        if !aside.withdrawn.contains(&id) {
            aside.withdrawn.push(id);
        }
    })
    .into_iter()
    .map(|(at, why)| {
        let plugin = at.file_name().unwrap_or_default().to_string_lossy();
        let marked = std::fs::remove_file(at.join(NOTED)).is_ok() || !is_noted(&at);
        let undone = if marked {
            format!(
                "its last update can be undone only while {plugin} says who is in the household"
            )
        } else {
            format!(
                "undoing its last update while {plugin} does not say who is in the household \
                 would let them in again: take {} away to rule that out",
                at.display()
            )
        };
        format!(
            "they could not be noted as removed with the earlier version of {plugin} kept here \
             ({}), so {undone}",
            why.meaning
        )
    })
    .collect()
}

/// Note in each version kept that the member known as `id` was not removed after all.
pub(crate) fn stays(ctx: &Ctx, id: &str) {
    changed(ctx, |aside| aside.withdrawn.retain(|one| one != id));
}

/// Write `change` into what describes each version kept that holds the household's accounts:
/// each it could not be read from or written into, with why.
fn changed(ctx: &Ctx, change: impl Fn(&mut Aside)) -> Vec<(std::path::PathBuf, Box<Problem>)> {
    let written = |at: &Path| {
        let about = at.join(ABOUT);
        let Some(mut aside) = record::read::<Option<Aside>>(Some(&about))? else {
            return Ok(());
        };
        if !crate::app::staying::holds_accounts(&aside.was) {
            return Ok(());
        }
        change(&mut aside);
        record::keep(Some(&about), &aside)
    };
    returning::every(ctx)
        .into_iter()
        .filter_map(|at| written(&at).err().map(|why| (at, why)))
        .collect()
}
