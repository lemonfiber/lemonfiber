//! The backups a removal leaves on this machine.

use std::path::Path;

use serde::Serialize;

use crate::app::engine::LOCKFILE;
use crate::backup::puts_back;
use crate::backup::run::spared::{spared, NOTED};
use crate::config::paths::Paths;
use crate::instant::Instant;
use crate::platform::Environment;

use super::in_place;

/// What an archive's name ends in.
const ARCHIVE: &str = ".tar.gz";

/// An archive a new install leaves when it prunes its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "UninstallMarked")]
pub struct Marked {
    /// What it is called.
    pub name: String,
    /// When it was made, where the platform says.
    pub made: Option<Instant>,
}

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
    /// The command that puts that one back on a new install, to be pasted into a shell of this
    /// machine as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub puts_back: Option<String>,
    /// When that one was made, where the platform says.
    pub newest_made: Option<Instant>,
    /// Each archive a new install leaves when it prunes its own, by name.
    pub marked: Vec<Marked>,
    /// Whether they were all that was left of what lemonfiber keeps on this machine when
    /// this was read.
    pub alone: bool,
    /// How to remove the directory for good, by hand.
    pub by_hand: String,
}

impl Backups {
    /// What lies in the backups directory of `paths` now, on a machine of `environment`, removed
    /// as `by_hand` says.
    #[must_use]
    pub fn standing(paths: &Paths, environment: Environment, by_hand: String) -> Self {
        let at = &paths.backups();
        let mut held = Self {
            at: at.display().to_string(),
            archives: 0,
            bytes: 0,
            newest: None,
            puts_back: None,
            newest_made: None,
            marked: Vec::new(),
            alone: false,
            by_hand,
        };
        let noted = spared(at).unwrap_or_default();
        let mut last = None;
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let Some(meta) = entry.metadata().ok().filter(|_| entry.file_name() != NOTED) else {
                continue;
            };
            held.bytes = held.bytes.saturating_add(meta.len());
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(ARCHIVE) {
                continue;
            }
            held.archives = held.archives.saturating_add(1);
            let written = meta.modified().ok().map(Instant::of);
            if noted.contains(&name) {
                held.marked.push(Marked {
                    name,
                    made: written,
                });
            }
            let made = (meta.modified().ok(), entry.path());
            if last.as_ref() < Some(&made) {
                held.newest = Some(entry.path().display().to_string());
                held.puts_back = Some(puts_back(environment, &entry.path()));
                held.newest_made = written;
                last = Some(made);
            }
        }
        held.marked.sort_by(|one, other| one.name.cmp(&other.name));
        held.alone = held.bytes > 0 && nothing_beside(paths);
        held
    }

    /// The name of the archive made last, where there is one.
    #[must_use]
    pub fn newest_name(&self) -> Option<String> {
        let name = Path::new(self.newest.as_ref()?).file_name()?;
        Some(name.to_string_lossy().into_owned())
    }
}

/// Whether lemonfiber's own two directories hold nothing but the backups, the locks an
/// operation holds the stack and its scheduled services with, and the files a removal left in
/// the place of a service's directories. One that cannot be read may hold more.
fn nothing_beside(paths: &Paths) -> bool {
    let left = [
        paths.backups(),
        paths.config_dir().join(LOCKFILE),
        paths.run_locks(),
    ];
    [paths.config_dir(), paths.data_dir()]
        .into_iter()
        .all(|root| match std::fs::read_dir(root) {
            Ok(mut entries) => entries.all(|entry| {
                entry.is_ok_and(|entry| {
                    let at = entry.path();
                    left.contains(&at) || (at == paths.stack() && in_place::alone(&at))
                })
            }),
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        })
}
