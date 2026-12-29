//! Where a service keeps its files beneath the project directory.

use std::path::{Path, PathBuf};

/// The directory beneath the project holding each service's own configuration, the one
/// every entry mounts `./config/<service>` from.
pub(crate) const CONFIGURATION_TREE: &str = "config";

/// The directory beneath `project` holding every service's own configuration, one
/// directory each.
pub(crate) fn services_config_dir(project: &Path) -> PathBuf {
    project.join(CONFIGURATION_TREE)
}

/// The directory beneath `project` the service `id` keeps its own configuration in: what
/// its container mounts, and so a directory whatever runs there can write anything into.
pub(crate) fn service_config_dir(project: &Path, id: &str) -> PathBuf {
    services_config_dir(project).join(id)
}

/// Where each service's own mount tree is kept, beneath the project and apart from its
/// configuration directory.
pub(crate) const MOUNT_TREE: &str = "mounts";

/// The directory beneath `project` holding every service's own mount tree, one directory
/// each.
pub(crate) fn services_mount_dir(project: &Path) -> PathBuf {
    project.join(MOUNT_TREE)
}

/// The directory beneath `project` the service `id` keeps its own mount tree in.
pub(crate) fn service_mount_dir(project: &Path, id: &str) -> PathBuf {
    services_mount_dir(project).join(id)
}
