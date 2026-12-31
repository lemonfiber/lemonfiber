//! Which of the files beside each other in the project directory a reset writes without
//! reverting an edit: one that is missing, and one lemonfiber wrote that has fallen behind.

use std::path::PathBuf;

use super::super::Ctx;
use crate::materialised::Decision;
use crate::stack::Failure;

/// Each file writing `text` as the project would write that nobody edited: the project itself,
/// and the profiles beside it.
///
/// # Errors
///
/// Where there is no project directory, or a file there cannot be read.
pub(crate) fn unwritten(ctx: &Ctx, text: &str) -> Result<Vec<PathBuf>, Failure> {
    let directory = super::directory(ctx).ok_or(Failure::NowhereToWrite)?;
    let profiles = super::profiled::keeping(ctx, text);
    let mut stale = Vec::new();
    for (name, text) in [(super::FILE, text), (super::profiled::FILE, &profiles)] {
        let decided = super::decided(ctx, name, text)?;
        if decided.is_some_and(|(decision, _)| decision == Decision::Write) {
            stale.push(directory.join(name));
        }
    }
    Ok(stale)
}

/// The labels file, where a reset writing `text` as the project writes it: where it is missing or
/// holds other labels, or where it writes one of the `secrets` files the labels are read from.
pub(crate) fn unlabelled(ctx: &Ctx, text: &str, secrets: &[PathBuf]) -> Option<PathBuf> {
    let directory = super::directory(ctx)?;
    let behind = !secrets.is_empty() || super::converging::unlabelled(ctx, &directory, text);
    behind.then(|| directory.join(crate::project::LABELS))
}
