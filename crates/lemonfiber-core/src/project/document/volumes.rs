//! The named volumes the document declares: the library's, kept on an NFS export, and the one
//! holding the program services inside another's network wait behind.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::config::storage::Export;
use crate::project::entry::{literal, LIBRARY_VOLUME};

/// The options every NFS library volume is mounted with, after the server's address:
/// version 4, read and write, and blocking until a dropped server returns rather than
/// handing a service a short read it would record as a corrupt import.
const NFS_OPTIONS: &str = "nfsvers=4,rw,hard,timeo=600,retrans=2";

/// A named volume the document declares.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum Volume {
    /// One a driver mounts from elsewhere.
    Driven {
        /// The driver that mounts it.
        driver: &'static str,
        /// What the driver is told.
        driver_opts: Mounted,
    },
    /// One the engine keeps under this name.
    Kept {
        /// Its name.
        name: String,
    },
}

/// The volume holding the program the services inside another's network wait behind, kept
/// under `name`, where `awaited` says one of them is written with it.
pub(crate) fn waiting(
    name: Option<String>,
    awaited: bool,
) -> impl Iterator<Item = (&'static str, Volume)> {
    name.filter(|_| awaited)
        .map(|name| {
            (
                crate::fence::VOLUME,
                Volume::Kept {
                    name: literal(&name),
                },
            )
        })
        .into_iter()
}

/// What the local driver is told to mount.
#[derive(Debug, Serialize)]
pub(crate) struct Mounted {
    /// The filesystem.
    #[serde(rename = "type")]
    kind: &'static str,
    /// The mount options, the server's address first.
    o: String,
    /// The export, as the mount names it.
    device: String,
}

/// The library's volume, where `nfs` keeps it and `taken` says something mounts it.
pub(crate) fn library(nfs: Option<&Export>, taken: bool) -> BTreeMap<&'static str, Volume> {
    nfs.filter(|_| taken)
        .map(|export| {
            (
                LIBRARY_VOLUME,
                Volume::Driven {
                    driver: "local",
                    driver_opts: Mounted {
                        kind: "nfs",
                        o: format!("addr={},{NFS_OPTIONS}", literal(&export.server)),
                        device: format!(":{}", literal(&export.path)),
                    },
                },
            )
        })
        .into_iter()
        .collect()
}
