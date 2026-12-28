//! The volume the document declares for a library kept on an NFS export.

use std::collections::BTreeMap;

use serde::Serialize;

use super::super::entry::{literal, LIBRARY_VOLUME};
use crate::config::storage::Export;

/// The options every NFS library volume is mounted with, after the server's address:
/// version 4, read and write, and blocking until a dropped server returns rather than
/// handing a service a short read it would record as a corrupt import.
const NFS_OPTIONS: &str = "nfsvers=4,rw,hard,timeo=600,retrans=2";

/// A named volume the document declares.
#[derive(Debug, Serialize)]
pub(crate) struct Volume {
    /// The driver that mounts it.
    driver: &'static str,
    /// What the driver is told.
    driver_opts: Mounted,
}

/// What the local driver is told to mount.
#[derive(Debug, Serialize)]
struct Mounted {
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
                Volume {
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
