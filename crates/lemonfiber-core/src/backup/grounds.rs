//! Where what a copy covers lies on this machine: lemonfiber's own configuration, and the
//! project directory the containers mount theirs from.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{area, Item};
use crate::app::engine::LOCKFILE;
use crate::app::project::WRITTEN;
use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::project::entry::{
    service_config_dir, service_mount_dir, services_config_dir, services_mount_dir,
    CONFIGURATION_TREE, MOUNT_TREE,
};
use crate::stack::Source;

/// What the project directory is called, as a part of a copy.
const STACK: &str = "materialised stack";

/// Where what a copy covers lies on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grounds {
    configuration: PathBuf,
    /// What lemonfiber keeps that is no part of its configuration, wherever it lies.
    apart: Vec<PathBuf>,
    project: PathBuf,
    own: bool,
}

impl Grounds {
    /// Of a stack this build carries, materialised where `paths` keeps it.
    #[must_use]
    pub fn carried(paths: &Paths) -> Self {
        Self {
            configuration: paths.config_dir().to_path_buf(),
            apart: vec![
                paths.stack(),
                paths.backups(),
                paths.copying(),
                paths.restoring(),
                paths.switching(),
                paths.awaited(),
                paths.restored(),
                paths.household_owed(),
                paths.household_restored(),
                paths.removed(),
                paths.config_dir().join(LOCKFILE),
                paths.run_locks(),
            ],
            project: paths.stack(),
            own: false,
        }
    }

    /// Of a stack the operator keeps in `directory`.
    #[must_use]
    pub fn own(paths: &Paths, directory: &Path) -> Self {
        Self {
            project: directory.to_path_buf(),
            own: true,
            ..Self::carried(paths)
        }
    }

    /// Of the stack `ctx` runs, with lemonfiber's own files where `paths` keeps them.
    pub(crate) fn of(ctx: &Ctx, paths: &Paths) -> Self {
        let carried = Self::carried(paths);
        Self {
            project: crate::app::project::directory(ctx).unwrap_or(carried.project),
            own: matches!(ctx.stack, Source::External(_)),
            configuration: carried.configuration,
            apart: carried.apart,
        }
    }

    /// lemonfiber's own configuration directory.
    #[must_use]
    pub fn configuration(&self) -> &Path {
        &self.configuration
    }

    /// What lies inside the configuration directory and is copied apart or not at all, as
    /// paths relative to it: the stack, the backups themselves, the reading of a copy and every
    /// file a hold is taken on.
    pub(super) fn beside_configuration(&self) -> Vec<PathBuf> {
        self.apart
            .iter()
            .chain([&self.project, &self.services(), &self.mounts()])
            .filter_map(|path| path.strip_prefix(&self.configuration).ok())
            .filter(|path| !path.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .chain(self.held())
            .collect()
    }

    /// Each file of the configuration directory a hold is taken on, by name.
    fn held(&self) -> Vec<PathBuf> {
        std::fs::read_dir(&self.configuration)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| crate::config::held::holds(&entry.path()))
            .map(|entry| PathBuf::from(entry.file_name()))
            .collect()
    }

    /// The directory holding every service's configuration, as the containers mount it.
    #[must_use]
    pub fn services(&self) -> PathBuf {
        services_config_dir(&self.project)
    }

    /// The configuration directory of the one service `name`.
    #[must_use]
    pub fn service(&self, name: &str) -> PathBuf {
        service_config_dir(&self.project, name)
    }

    /// The directory holding every service's own mount tree.
    #[must_use]
    pub fn mounts(&self) -> PathBuf {
        services_mount_dir(&self.project)
    }

    /// The mount tree of the one service `name`.
    #[must_use]
    pub fn mounted(&self, name: &str) -> PathBuf {
        service_mount_dir(&self.project, name)
    }

    /// The name of every directory in the one at `within` that could be a service's, a link
    /// that leads to no file included. Any other is nothing the engine is asked for.
    pub(super) fn directories(within: &Path) -> BTreeSet<String> {
        std::fs::read_dir(within)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                entry.file_type().is_ok_and(|kind| {
                    kind.is_dir() || (kind.is_symlink() && !entry.path().is_file())
                })
            })
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| super::Area::names_a_service(name))
            .collect()
    }

    /// Every service with a directory of its own here, by name.
    pub(crate) fn standing(&self) -> BTreeSet<String> {
        [self.services(), self.mounts()]
            .iter()
            .flat_map(|within| Self::directories(within))
            .collect()
    }

    /// What a copy of the whole stack takes of the project directory beside the services'
    /// own directories: all of it where this build carries the stack, and only what
    /// lemonfiber writes there where the operator keeps it.
    pub(super) fn stack(&self) -> Vec<Item> {
        if !self.own {
            return vec![Item {
                source: self.project.clone(),
                archive_path: area::STACK.to_owned(),
                label: STACK.to_owned(),
                left_out: [CONFIGURATION_TREE, MOUNT_TREE].map(PathBuf::from).to_vec(),
            }];
        }
        WRITTEN
            .into_iter()
            .map(|part| Item {
                source: self.project.join(part),
                archive_path: format!("{}/{part}", area::STACK),
                label: format!("{STACK} ({part})"),
                left_out: Vec::new(),
            })
            .collect()
    }

    /// Each path inside an archive an entry of the project directory must lie under, with
    /// the directory it unpacks into.
    pub(super) fn restored(&self) -> Vec<(String, PathBuf)> {
        self.stack()
            .into_iter()
            .map(|item| (item.archive_path, self.project.clone()))
            .collect()
    }
}
