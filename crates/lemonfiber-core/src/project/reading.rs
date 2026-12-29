//! What the project's values are read from beyond the manifest and the register.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::PathBuf;

use crate::config::storage::Export;
use crate::fence::lasting::Lifts;
use crate::fence::{Looked, Program};
use crate::model::MovedReport;
use crate::platform::Environment;
use crate::ports::docker::Start;

/// What the project's values are read from beyond the manifest and the register.
pub struct Reading<'a> {
    /// The operator's value for the named setting, where one is recorded.
    pub setting: &'a dyn Fn(&str) -> Option<String>,
    /// The named service's secrets file, where it names a secret and has somewhere to keep one.
    pub secrets_file: &'a dyn Fn(&str) -> Option<PathBuf>,
    /// The group that owns the host's render devices, where the host has them.
    pub render_group: Option<u32>,
    /// The NFS export the library is kept on, where it is kept on one.
    pub nfs: Option<&'a Export>,
    /// Where standing beside an existing setup moved each service's published port.
    pub moved: &'a [MovedReport],
    /// The project's name, which Compose labels everything it makes for it with.
    pub name: &'a str,
    /// The operator's value for a variable of their environment file, where one is
    /// written: who the services run as, the time zone, where the library is kept and
    /// the interface the household tier is published on. Never a secret.
    pub operator: &'a dyn Fn(&str) -> Option<String>,
    /// The image the pass service runs, pinned by its digest, where one is pinned for this release.
    pub pass: Option<&'a str>,
    /// Whether a secret, by its name in the secret store, holds a value.
    pub held: &'a dyn Fn(&str) -> bool,
    /// The image a fence runs, pinned by its digest, where this build's bundle pins one.
    pub fence: Option<&'a str>,
    /// The image an egress runs, pinned by its digest, where this build's bundle pins one.
    pub egress: Option<&'a str>,
    /// The addresses of the engine's host, as the engine last answered them.
    pub host: &'a [IpAddr],
    /// Each network of the project, by declared name, as the engine last answered it.
    pub networks: &'a BTreeMap<String, crate::fence::Answered>,
    /// Whether the engine's containers held the rules a fence installs, as the engine
    /// last answered.
    pub nftables: bool,
    /// How each image a service inside another's network runs starts, by the image, as the
    /// engine last answered; none where no engine is asked, and each such service is then
    /// written with its image's own start and nothing ahead of it.
    pub starts: Option<&'a BTreeMap<String, Start>>,
    /// Where what is mounted in the containers of each of those images comes to lie, by the
    /// image, as the engine last answered.
    pub lying: &'a BTreeMap<String, Looked>,
    /// What the engine last showed of the program that waits ahead of such a service.
    pub program: Program,
    /// What the engine was last shown to take of a network closed from its first moment, for
    /// each guard's image.
    pub lifts: &'a BTreeMap<String, Lifts>,
    /// Where every service and network is placed once each part being installed is, where
    /// any is: what each fence is handed from its first start.
    pub coming: Option<&'a crate::topology::Topology>,
    /// The user and group owning the stack directory, root's handed to the fallback user,
    /// where that owner can be read.
    pub owner: Option<(u32, u32)>,
    /// What this machine calls itself, as it last answered.
    pub machine: Option<&'a str>,
    /// The platform, which decides whether the household is handed that name.
    pub environment: Environment,
}

/// No network answered by the engine.
static NO_NETWORKS: BTreeMap<String, crate::fence::Answered> = BTreeMap::new();

/// Nothing answered of where any image's mounts lie.
static NO_LYING: BTreeMap<String, Looked> = BTreeMap::new();

/// Nothing shown of any guard's image.
static NO_LIFTS: BTreeMap<String, Lifts> = BTreeMap::new();

impl Reading<'_> {
    /// Nothing recorded, no secrets file, no render devices, the library on this machine,
    /// nothing moved and the project named for the product.
    #[must_use]
    pub const fn bare() -> Reading<'static> {
        Reading {
            setting: &|_| None,
            secrets_file: &|_| None,
            render_group: None,
            nfs: None,
            moved: &[],
            name: crate::PRODUCT,
            operator: &|_| None,
            pass: None,
            held: &|_| false,
            fence: None,
            egress: None,
            host: &[],
            networks: &NO_NETWORKS,
            nftables: false,
            starts: None,
            lying: &NO_LYING,
            program: Program::Unshown,
            lifts: &NO_LIFTS,
            coming: None,
            owner: None,
            machine: None,
            environment: Environment::Unsupported,
        }
    }
}
