//! What of a service's files a backup does not hold, or not wholly, by name.

use std::path::{Path, PathBuf};

use serde::Serialize;

use lemonfiber_platform::fs::{has_access_list, SAYS_ACCESS_LISTS};

use super::copied::Weighed;

/// Some of one service's files, by the path each has or would have had in the backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ServiceFiles")]
pub struct Named {
    /// The service they are of.
    pub service: String,
    /// Each of them.
    pub paths: Vec<PathBuf>,
}

/// The access lists of the services' files, which no backup holds: a file that had one may
/// come back with wider rights for its group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct AccessLists {
    /// Whether this machine can say that a file has one. Where it cannot, the rest is empty
    /// and says nothing about the files.
    pub looked: bool,
    /// Each file and directory found to have one, by service.
    pub found: Vec<Named>,
    /// Each service with a directory this user may not look into, whose files may have more.
    pub unseen: Vec<String>,
}

impl AccessLists {
    /// The access lists of the files a copy of `services` takes.
    pub(super) fn of(services: &[Weighed]) -> Self {
        let mut lists = Self {
            looked: SAYS_ACCESS_LISTS,
            ..Self::default()
        };
        if !lists.looked {
            return lists;
        }
        for one in services {
            let mut read = Read::default();
            for directory in &one.service.directories {
                let (at, tree) = (directory.place.at(), &directory.tree);
                let left_out: Vec<PathBuf> =
                    tree.left_out.iter().map(|path| at.join(path)).collect();
                read.beneath(at, &tree.kept_as, &left_out);
            }
            let service = one.served.name.clone();
            if read.is_shut {
                lists.unseen.push(service.clone());
            }
            if !read.found.is_empty() {
                lists.found.push(Named {
                    service,
                    paths: read.found,
                });
            }
        }
        lists
    }
}

/// What a walk of a service's files found.
#[derive(Default)]
struct Read {
    found: Vec<PathBuf>,
    is_shut: bool,
}

impl Read {
    /// Look at the file or directory at `at`, which a copy calls `name`, and at everything
    /// beneath it but `left_out`.
    fn beneath(&mut self, at: &Path, name: &Path, left_out: &[PathBuf]) {
        if left_out.iter().any(|left| left == at) {
            return;
        }
        if has_access_list(at) {
            self.found.push(name.to_path_buf());
        }
        if !std::fs::symlink_metadata(at).is_ok_and(|meta| meta.is_dir()) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(at) else {
            self.is_shut = true;
            return;
        };
        let mut entries: Vec<_> = entries.flatten().map(|entry| entry.file_name()).collect();
        entries.sort();
        for entry in entries {
            self.beneath(&at.join(&entry), &name.join(&entry), left_out);
        }
    }
}

#[cfg(test)]
mod tests;
