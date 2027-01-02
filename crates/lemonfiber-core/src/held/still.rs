//! That nothing writes a mount point while what lies in it is handed over.
//!
//! A container that writes there could put a link in the place of a directory between the look
//! at it and its use, so each of them is asked for first, by the engine's own word.

use std::path::{Path, PathBuf};

use super::Refused;
use crate::ports::docker::{Trees, Unmoved, Writing};

/// Hold that no container that is not stopped may write the directory `path`, or the one it leads
/// to where it is a link, nor is one of `own`, whose mounts may go by another name. The engine is
/// asked only where that is a mount point.
///
/// # Errors
///
/// Where one may, naming the directory and the containers, and where the engine does not say.
pub async fn unwritten(
    engine: &dyn Trees,
    path: &Path,
    own: impl Fn(&Writing) -> bool + Send,
) -> Result<(), Refused> {
    let at = whole(path.to_path_buf());
    if lemonfiber_platform::fs::is_mount_point(&at) {
        unheld(engine, &at, own).await
    } else {
        Ok(())
    }
}

/// [`unwritten`], of the mount point `at`.
async fn unheld(
    engine: &dyn Trees,
    at: &Path,
    own: impl Fn(&Writing) -> bool + Send,
) -> Result<(), Refused> {
    let writing = engine.writing().await.map_err(Unmoved::from)?;
    let writes = |one: &&Writing| own(one) || one.sources.iter().any(|from| share(from, at));
    let by: Vec<&str> = writing
        .iter()
        .filter(writes)
        .map(|one| one.name.as_str())
        .collect();
    if by.is_empty() {
        return Ok(());
    }
    Err(Refused::Written {
        at: at.to_path_buf(),
        by: by.join(", "),
    })
}

/// Whether what the engine calls `source` holds `at` or lies in it, through any link on the way.
fn share(source: &Path, at: &Path) -> bool {
    let source = whole(crate::within::as_here(source));
    let at = whole(at.to_path_buf());
    source.starts_with(&at) || at.starts_with(&source)
}

/// `path` with every link on the way followed, or as it is where it leads nowhere.
fn whole(path: PathBuf) -> PathBuf {
    path.canonicalize().unwrap_or(path)
}

#[cfg(test)]
mod tests;
