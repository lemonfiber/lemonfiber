//! What a service's entry mounts: the library where it asked for it, its own configuration
//! directory, the directory of the service it fronts and of its rehearsal sibling, and each
//! path from its own mount tree and the pictures its page shows, each only where the model
//! allows it; and the program it waits behind, where it runs inside another's network.

use std::collections::BTreeSet;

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

/// What a mount is of.
enum Of {
    /// The library.
    Library,
    /// A directory beneath the project directory, or a volume the project declares.
    Named(String),
}

/// One mount of a service.
struct Taken<'u> {
    /// What it is of.
    of: Of,
    /// Where it lands.
    to: &'u str,
    /// Whether it is read-only.
    ro: bool,
}

/// What `unit` has mounted: the library where it asked for it, its own configuration
/// directory, each path mounted from its own mount tree, and the pictures its page shows.
fn taken<'u>(unit: &Unit<'u>) -> Vec<Taken<'u>> {
    let service = literal(unit.id);
    let takes_data = unit.library.mounted();
    let configured = |of: &str| Of::Named(format!("./{CONFIGURATION_TREE}/{}", literal(of)));
    let mut taken = Vec::new();
    if takes_data {
        taken.push(Taken {
            of: Of::Library,
            to: LIBRARY_TARGET,
            ro: unit.library == Library::Read,
        });
    }
    taken.extend(unit.config_path.map(|path| Taken {
        of: configured(unit.id),
        to: configuration(path),
        ro: unit.config_ro,
    }));
    if let Some((fronted, to)) = unit.shares.filter(|(_, to)| is_target(to, takes_data)) {
        let rehearsed = unit.rehearses.filter(|(_, at)| is_target(at, takes_data));
        taken.extend(
            std::iter::once((fronted, to))
                .chain(rehearsed)
                .map(|(of, to)| Taken {
                    of: configured(of),
                    to,
                    ro: false,
                }),
        );
    }
    taken.extend(
        mounts(unit.mounts, takes_data).map(|Mount { from, to, ro }| Taken {
            of: Of::Named(format!("./{MOUNT_TREE}/{service}/{}", literal(from))),
            to,
            ro: *ro,
        }),
    );
    taken.extend(
        unit.pictures
            .filter(|to| is_target(to, takes_data))
            .map(|to| Taken {
                of: Of::Named(format!("./{MOUNT_TREE}/{service}/{PICTURES}")),
                to,
                ro: true,
            }),
    );
    taken
}

/// Each mount `unit`'s entry is written with, and the program it waits behind, where it
/// waits behind one.
pub(super) fn volumes(unit: &Unit<'_>, values: &Values<'_>) -> Vec<String> {
    taken(unit)
        .into_iter()
        .chain(unit.awaits.as_ref().map(|_| Taken {
            of: Of::Named(crate::fence::VOLUME.to_owned()),
            to: crate::fence::WAITING_IN,
            ro: true,
        }))
        .map(|Taken { of, to, ro }| match of {
            Of::Named(source) => mounted(&source, to, ro),
            Of::Library if values.nfs.is_some() => mounted(LIBRARY_VOLUME, to, ro),
            Of::Library => mounted(&operated(values, DATA_ROOT_KEY, LIBRARY), to, ro),
        })
        .collect()
}

/// Each path something of `unit`'s own is mounted at in it, its scratch in memory included.
pub(in crate::project) fn mounted_at(unit: &Unit<'_>) -> BTreeSet<String> {
    taken(unit)
        .into_iter()
        .map(|one| one.to)
        .chain(tmpfs(unit.tmpfs, unit.library.mounted()).map(String::as_str))
        .map(str::to_owned)
        .collect()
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
