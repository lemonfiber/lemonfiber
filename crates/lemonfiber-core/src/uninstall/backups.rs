//! The backups a removal leaves on this machine.

use std::path::Path;

use serde::Serialize;

/// What an archive's name ends in.
const ARCHIVE: &str = ".tar.gz";

/// The directory the backups lie in, which a removal leaves with everything in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "UninstallBackups")]
pub struct Backups {
    /// Where it is.
    pub at: String,
    /// How many archives it holds.
    pub archives: usize,
    /// What everything in it occupies.
    pub bytes: u64,
    /// The archive made last, where there is one: what a new install is given back from.
    pub newest: Option<String>,
    /// How to remove the directory for good, by hand.
    pub by_hand: String,
}

impl Backups {
    /// What lies at `at` now, removed as `by_hand` says.
    #[must_use]
    pub fn standing(at: &Path, by_hand: String) -> Self {
        let mut held = Self {
            at: at.display().to_string(),
            archives: 0,
            bytes: 0,
            newest: None,
            by_hand,
        };
        let mut last = None;
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            held.bytes = held.bytes.saturating_add(meta.len());
            if !entry.file_name().to_string_lossy().ends_with(ARCHIVE) {
                continue;
            }
            held.archives = held.archives.saturating_add(1);
            let made = (meta.modified().ok(), entry.path());
            if last.as_ref() < Some(&made) {
                held.newest = Some(entry.path().display().to_string());
                last = Some(made);
            }
        }
        held
    }
}
