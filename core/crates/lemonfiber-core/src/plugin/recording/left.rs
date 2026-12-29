//! What a scheduled service's runs leave in its directory, shipped beside its recordings:
//! the recording never runs the service, so its adapter's cases are asked over these.

use std::path::{Path, PathBuf};

use crate::plugin::installed::Placed;
use crate::plugin::program::tree;

/// The most files one service's recording files may number.
const MOST_FILES: usize = 1024;

/// The most bytes one service's recording files may weigh in all.
const MOST_BYTES: u64 = 8 * 1024 * 1024;

/// What the step that reads and writes them is called where it fails.
pub(super) const LEFT: &str = "recording files";

/// Where `service`'s recording files are, beneath the plugin's source at `root`.
fn at(root: &Path, service: &str) -> PathBuf {
    root.join("recordings").join(service).join("files")
}

/// Each of `service`'s recording files with its path beneath their directory, sorted;
/// none where it ships none, and why not where they cannot be read or pass the bounds.
pub(super) fn read(root: &Path, service: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    tree(
        root,
        &at(root, service),
        (MOST_FILES, MOST_BYTES),
        &format!("service {service}'s recording files"),
    )
}

/// Refused where `placed` ships recording files and declares no schedule: it is started
/// for its recording, and writes its own.
pub(super) fn scheduled(root: &Path, placed: &Placed) -> Result<(), String> {
    if placed.fields.schedule.is_none()
        && std::fs::symlink_metadata(at(root, &placed.service)).is_ok()
    {
        return Err(format!(
            "recordings/{0}/files holds what a scheduled run leaves, and {0} declares no \
             schedule",
            placed.service
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
