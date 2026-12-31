//! Running an image's own program once, in a container of its own.
//!
//! Every container this starts is new, from the image the caller names by digest, with
//! no mount but the one directory or volume it is handed, and removed when the run ends whatever it
//! came to. A proof's run joins no network and pulls no image. The runs of the fence image
//! pull the image they pin: the one asking whether the engine's containers can hold a
//! fence's rules joins no network and is given `NET_ADMIN` back, and the one that reads
//! the engine host's own addresses joins the host's network and holds no capability.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use thiserror::Error;

/// How old what a run leaves on the machine has to be before a later run takes it for
/// left behind: past any run's limit, with room to make and remove its container.
pub const LEFT_BEHIND: Duration = Duration::from_secs(600);

/// One run, as the caller settled it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The image, as `image@sha256:…`.
    pub image: String,
    /// The program run in place of the image's own entrypoint, where one is.
    pub program: Option<String>,
    /// Each argument handed to the program.
    pub args: Vec<String>,
    /// Its whole environment, as `NAME=value`.
    pub env: Vec<String>,
    /// What it is handed on its standard input, which then ends; nothing where it has none.
    pub handed: Option<Handed>,
    /// Who it runs as, as `uid:gid`, or nothing for the image's own choice.
    pub user: Option<String>,
    /// What it may not gain once started.
    pub security_opt: Vec<String>,
    /// The kernel capabilities it starts without.
    pub cap_drop: Vec<String>,
    /// The kernel capabilities it is given back.
    pub cap_add: Vec<String>,
    /// The kernel settings its network starts with, by name.
    pub sysctls: BTreeMap<String, String>,
    /// Each device on the engine's machine passed into it, as `host:container`.
    pub devices: Vec<String>,
    /// Each path it holds in memory, with the options it is mounted under.
    pub tmpfs: BTreeMap<String, String>,
    /// How many processes it may hold.
    pub pids_limit: i64,
    /// Whether its root filesystem is read-only.
    pub read_only: bool,
    /// Its memory ceiling in bytes, where it has one.
    pub memory: Option<i64>,
    /// The directory on the engine's machine bound into it, where it has one.
    pub bound: Option<Bound>,
    /// How long it may take before it is stopped.
    pub within: Duration,
    /// The most of its standard output that is read.
    pub read_at_most: usize,
    /// The network it joins.
    pub network: Joined,
    /// Whether the engine pulls the image first, where it may reach a registry.
    pub pull: bool,
}

/// What a run is handed on its standard input alone, never written where it is debugged.
#[derive(Clone, PartialEq, Eq)]
pub struct Handed(Vec<u8>);

impl Handed {
    /// `bytes`, to be handed over.
    #[must_use]
    pub const fn of(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The bytes, for the one place that hands them over.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Debug for Handed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(WITHHELD)
    }
}

/// What stands for what is handed over wherever it is debugged.
const WITHHELD: &str = "<withheld>";

/// The network a run's container joins.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Joined {
    /// None at all, as every proof's run.
    #[default]
    Nothing,
    /// The engine's own bridge, for the run that tries what a tunnel is opened with and has to
    /// reach where the tunnel ends.
    Outside,
    /// The engine host's own, for the run that reads the host's addresses and holds no
    /// capability.
    Host,
    /// None at all, its hosts file giving this name the address a container reaches the
    /// engine's host at, for the run that reads that address.
    HostNamed(String),
    /// The network namespace of the running container with this id, for the run that asks
    /// a service publishing no port from inside the namespace it listens in.
    Namespace(String),
}

/// What is mounted at a path inside the container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    /// What is mounted.
    pub source: Source,
    /// Where it lands inside the container.
    pub target: String,
    /// Whether the container may only read it.
    pub read_only: bool,
}

/// What a run mounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A directory on the engine's machine.
    Directory(PathBuf),
    /// A volume the engine keeps, made for the project where it keeps none by that name, and
    /// filled from what the image holds at the mount's path where it is empty.
    Volume {
        /// Its name.
        name: String,
        /// The project it is made for.
        project: String,
        /// The name the project declares it under.
        declared: String,
    },
}

/// What a run came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// How it ended.
    pub ended: Ended,
    /// What it wrote to standard output, up to the most the run reads.
    pub stdout: Vec<u8>,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// It exited with this status.
    Exited(i64),
    /// It was still running at its time limit and was stopped.
    Overran,
}

/// Why a run could not be made.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Unran {
    /// The engine could not be reached.
    #[error("the container engine could not be reached: {reason}")]
    Unreachable {
        /// The transport's own words.
        reason: String,
    },
    /// The engine does not hold the image at the digest asked for, and pulls nothing.
    #[error("the engine does not hold {image}, and a proof pulls no image")]
    NoImage {
        /// The image, as it was asked for.
        image: String,
    },
    /// The engine could not fetch the image, so it created no container.
    #[error("the container engine refused the run: {reason}")]
    Unfetched {
        /// The engine's own words.
        reason: String,
    },
    /// The engine refused to create, start or watch the container.
    #[error("the container engine refused the run: {reason}")]
    Refused {
        /// The engine's own words.
        reason: String,
    },
    /// The engine did not start the container within the time a start is given.
    #[error("the container engine did not start the container within {seconds} seconds")]
    Unstarted {
        /// How long it was given, in seconds.
        seconds: u64,
    },
}

/// Runs an image's own program once.
#[async_trait]
pub trait Program: Send + Sync {
    /// Create, start, read, wait on and remove one container for `run`.
    ///
    /// # Errors
    ///
    /// [`Unran`] where the engine cannot be reached, does not hold or cannot fetch the
    /// image, or refuses the container; nothing is left behind in any of them.
    async fn run(&self, run: &Run) -> Result<Ran, Unran>;
}

#[cfg(test)]
mod tests;
