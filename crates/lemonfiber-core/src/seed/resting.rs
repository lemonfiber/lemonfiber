//! The file that has a media server watch a media folder holding nothing.
//!
//! A media server may leave a folder that holds nothing out of its looks and not watch it,
//! so the first title filed there stays unseen until its next scheduled one. A hidden file
//! in it is enough for it to be watched, and no media server takes one for a title.

use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::ports::filesystem::{Beneath, Fault};

/// What the file is called.
const NAME: &str = ".lemonfiber";

/// All the file holds.
const WORDS: &str = "lemonfiber put this file here so that your media server watches this \
                     folder while it is empty.\n";

/// What the file is, in the list an operator checks before a removal.
pub(crate) const WHAT: &str =
    "the file that has your media server watch this folder while it is empty";

/// Put the file in `folder`, beneath `data_root`, where that holds nothing.
pub(super) async fn put(ctx: &Ctx, folder: &Path, data_root: &Path) -> Result<bool, Fault> {
    ctx.seams
        .filesystem
        .put_in_empty(&folder.join(NAME), data_root, WORDS)
        .await
}

/// Every such file beneath `data_root` that still holds exactly those words.
pub(crate) async fn held(ctx: &Ctx, data_root: &Path) -> Vec<PathBuf> {
    let mut held = Vec::new();
    for folder in super::run::media_folders(data_root) {
        let at = folder.join(NAME);
        if ours(ctx, &at, data_root).await {
            held.push(at);
        }
    }
    held
}

/// Whether `at` still holds exactly the words lemonfiber put in it.
pub(crate) async fn ours(ctx: &Ctx, at: &Path, data_root: &Path) -> bool {
    let read = ctx.seams.filesystem.read_beneath(at, data_root).await;
    read == Beneath::Read(WORDS.to_owned())
}

/// Whether `at` is called what the file is called.
pub(crate) fn named(at: &Path) -> bool {
    at.file_name().is_some_and(|name| name == NAME)
}

#[cfg(test)]
pub(crate) fn words() -> &'static str {
    WORDS
}
