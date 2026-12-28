//! What a service's entry mounts: the library where it asked for it, its own configuration
//! directory, the directory of the service it fronts and of its rehearsal sibling, and each
//! path from its own mount tree and the pictures its page shows, each only where the model
//! allows it; and the program it waits behind, where it runs inside another's network.

use lemonfiber_manifest::container::{
    is_source, is_target, lies_inside, shares_a_source, Mount, CONFIGURATION, PICTURES,
};

use super::{
    literal, operated, Unit, Values, CONFIGURATION_TREE, LIBRARY, LIBRARY_TARGET, LIBRARY_VOLUME,
    MOUNT_TREE,
};
use crate::config::DATA_ROOT_KEY;

/// How a service takes the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Library {
    /// It is not mounted.
    Apart,
    /// It is mounted to be written.
    Taken,
    /// It is mounted read-only.
    Read,
}

impl Library {
    /// How a service declaring `takes_data` and `data_ro` takes it.
    #[must_use]
    pub const fn declared(takes_data: bool, data_ro: bool) -> Self {
        match (takes_data, data_ro) {
            (false, _) => Self::Apart,
            (true, false) => Self::Taken,
            (true, true) => Self::Read,
        }
    }

    /// Whether it is mounted at all.
    #[must_use]
    pub const fn mounted(self) -> bool {
        !matches!(self, Self::Apart)
    }
}

/// The library where it asked for it, its own configuration directory, each path mounted
/// from its own mount tree, and the pictures its page shows.
pub(super) fn volumes(unit: &Unit<'_>, values: &Values<'_>) -> Vec<String> {
    let service = literal(unit.id);
    let mut volumes = Vec::new();
    let takes_data = unit.library.mounted();
    if takes_data {
        let from = match values.nfs {
            Some(_) => LIBRARY_VOLUME.to_owned(),
            None => operated(values, DATA_ROOT_KEY, LIBRARY),
        };
        volumes.push(mounted(
            &from,
            LIBRARY_TARGET,
            unit.library == Library::Read,
        ));
    }
    volumes.extend(unit.config_path.map(|path| {
        mounted(
            &format!("./{CONFIGURATION_TREE}/{service}"),
            configuration(path),
            unit.config_ro,
        )
    }));
    if let Some((fronted, to)) = unit.shares.filter(|(_, to)| is_target(to, takes_data)) {
        volumes.push(mounted(
            &format!("./{CONFIGURATION_TREE}/{}", literal(fronted)),
            to,
            false,
        ));
        if let Some((sibling, at)) = unit.rehearses.filter(|(_, at)| is_target(at, takes_data)) {
            volumes.push(mounted(
                &format!("./{CONFIGURATION_TREE}/{}", literal(sibling)),
                at,
                false,
            ));
        }
    }
    volumes.extend(
        mounts(unit.mounts, takes_data).map(|Mount { from, to, ro }| {
            mounted(
                &format!("./{MOUNT_TREE}/{service}/{}", literal(from)),
                to,
                *ro,
            )
        }),
    );
    volumes.extend(
        unit.pictures
            .filter(|to| is_target(to, takes_data))
            .map(|to| mounted(&format!("./{MOUNT_TREE}/{service}/{PICTURES}"), to, true)),
    );
    volumes.extend(
        unit.awaits
            .as_ref()
            .map(|_| mounted(crate::fence::VOLUME, crate::fence::WAITING_IN, true)),
    );
    volumes
}

/// Where a configuration directory lands: where it is declared, where that is a target
/// the model allows, and the model's own default otherwise.
pub(crate) fn configuration(declared: &str) -> &str {
    if is_target(declared, true) {
        declared
    } else {
        CONFIGURATION
    }
}

/// Each further mount the model allows: a source inside its own mount tree, inside no
/// other of its sources and the source of no other mount, landing where a mount may land.
pub(crate) fn mounts(all: &[Mount], takes_data: bool) -> impl Iterator<Item = &Mount> {
    all.iter()
        .enumerate()
        .filter(move |(index, mount)| {
            is_source(&mount.from)
                && is_target(&mount.to, takes_data)
                && !shares_a_source(all, *index)
                && !all
                    .iter()
                    .any(|other| lies_inside(&mount.from, &other.from))
        })
        .map(|(_, mount)| mount)
}

/// Each scratch path in memory the model allows.
pub(crate) fn tmpfs(all: &[String], takes_data: bool) -> impl Iterator<Item = &String> {
    all.iter().filter(move |path| is_target(path, takes_data))
}

/// One bind mount of `source` at `to`.
fn mounted(source: &str, to: &str, ro: bool) -> String {
    let mode = if ro { ":ro" } else { "" };
    format!("{source}:{}{mode}", literal(to))
}
