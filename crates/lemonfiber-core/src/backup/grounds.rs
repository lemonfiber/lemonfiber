//! Where what a copy covers lies on this machine: lemonfiber's own configuration, and the
//! project directory the containers mount theirs from.

use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::{beneath, Mount};

use super::{area, Item};
use crate::app::engine::LOCKFILE;
use crate::app::project::WRITTEN;
use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::project::entry::{
    service_config_dir, services_config_dir, CONFIGURATION_TREE, MOUNT_TREE,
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
    /// What a copy leaves out of the services' mount trees, as paths beneath them.
    rebuilt: Vec<PathBuf>,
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
                paths.config_dir().join(LOCKFILE),
                paths.run_locks(),
            ],
            project: paths.stack(),
            own: false,
            rebuilt: Vec::new(),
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
            rebuilt: carried.rebuilt,
        }
    }

    /// The same, a copy leaving `rebuilt` out of the services' mount trees, each a path beneath
    /// them.
    pub(crate) fn without(self, rebuilt: Vec<PathBuf>) -> Self {
        Self { rebuilt, ..self }
    }

    /// The directory of its own `service`, whose mounts are `mounts`, keeps `path` in, one it
    /// says it rebuilds, and where that is: the directory may be a link the operator made.
    pub(crate) fn kept(&self, service: &str, mounts: &[Mount], path: &str) -> (PathBuf, PathBuf) {
        let tree = if beneath(mounts, path).is_some() {
            self.project.join(MOUNT_TREE)
        } else {
            self.services()
        };
        let own = tree.join(service);
        let at = own.join(path);
        (own, at)
    }

    /// lemonfiber's own configuration directory.
    #[must_use]
    pub fn configuration(&self) -> &Path {
        &self.configuration
    }

    /// What lies inside the configuration directory and is copied apart or not at all, as
    /// paths relative to it: the stack, the backups themselves, the reading of a copy, and
    /// every lock.
    pub(super) fn beside_configuration(&self) -> Vec<PathBuf> {
        self.apart
            .iter()
            .chain([&self.project])
            .filter_map(|path| path.strip_prefix(&self.configuration).ok())
            .filter(|path| !path.as_os_str().is_empty())
            .map(Path::to_path_buf)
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

    /// Each service whose configuration directory is a link, by name.
    pub(super) fn linked(&self) -> Vec<String> {
        let mut linked: Vec<String> = std::fs::read_dir(self.services())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_symlink()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        linked.sort();
        linked
    }

    /// What a copy of the whole stack takes of the project directory beside the services'
    /// configuration: all of it where this build carries the stack, and only what
    /// lemonfiber writes there where the operator keeps it.
    pub(super) fn stack(&self) -> Vec<Item> {
        if !self.own {
            let rebuilt = self.rebuilt.iter();
            let left_out = rebuilt.map(|path| Path::new(MOUNT_TREE).join(path));
            return vec![Item {
                source: self.project.clone(),
                archive_path: area::STACK.to_owned(),
                label: STACK.to_owned(),
                left_out: std::iter::once(PathBuf::from(CONFIGURATION_TREE))
                    .chain(left_out)
                    .collect(),
            }];
        }
        WRITTEN
            .into_iter()
            .chain([MOUNT_TREE])
            .map(|part| Item {
                source: self.project.join(part),
                archive_path: format!("{}/{part}", area::STACK),
                label: format!("{STACK} ({part})"),
                left_out: if part == MOUNT_TREE {
                    self.rebuilt.clone()
                } else {
                    Vec::new()
                },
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
