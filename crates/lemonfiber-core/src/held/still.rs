//! That nothing writes a mount point while a switch works inside it.
//!
//! A switch keeps what it stages and replaces inside a mount point, since that cannot be
//! renamed. A container that writes there could put a link in the place of either between the
//! look at it and its use, so every one of them is stopped first, by the engine's own word.

use std::path::{Path, PathBuf};

use super::Refused;
use super::switching::Place;
use crate::ports::docker::{Trees, Unmoved, Writing};

/// Hold that no container that is not stopped may write a mount point of `places`, nor is one of
/// `own`, whose mounts may go by another name. The engine is asked only where one is a mount
/// point.
///
/// # Errors
///
/// Where one may, naming the place and the containers, and where the engine does not say.
pub async fn unwritten(
    engine: &dyn Trees,
    places: &[Place],
    own: impl Fn(&Writing) -> bool + Send,
) -> Result<(), Refused> {
    let mounted: Vec<&Place> = places.iter().filter(|place| place.is_mounted()).collect();
    if mounted.is_empty() {
        return Ok(());
    }
    let writing = engine.writing().await.map_err(Unmoved::from)?;
    for place in mounted {
        let at = place.at();
        let writes = |one: &&Writing| own(one) || one.sources.iter().any(|from| share(from, at));
        let by: Vec<&str> = writing
            .iter()
            .filter(writes)
            .map(|one| one.name.as_str())
            .collect();
        if !by.is_empty() {
            return Err(Refused::Written {
                at: at.to_path_buf(),
                by: by.join(", "),
            });
        }
    }
    Ok(())
}

/// Whether what the engine calls `source` holds `at` or lies in it, through any link on the way.
fn share(source: &Path, at: &Path) -> bool {
    let whole = |path: PathBuf| path.canonicalize().unwrap_or(path);
    let source = whole(crate::within::as_here(source));
    let at = whole(at.to_path_buf());
    source.starts_with(&at) || at.starts_with(&source)
}

#[cfg(test)]
mod tests;
