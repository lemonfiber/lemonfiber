//! The line that stands in the place of a media server lemonfiber does not run: a program
//! of the egress image, under that server's service id, carrying requests to the one address
//! the operator gave and to no other. What it is handed holds no secret.

pub(crate) mod asking;

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

use lemonfiber_manifest::container::{Checked, Constant, Value};
use serde::{Deserialize, Serialize};

/// The word the egress image's program is run with to be the line.
pub(crate) const RUN: &str = "line";

/// The variable it reads the server's address from, its base URL included.
pub const ADDRESS: &str = "LINE_ADDRESS";

/// The variable it reads the SHA-256 of the one certificate it takes from the server from.
pub const CERTIFICATE_SHA256: &str = "LINE_CERTIFICATE_SHA256";

/// The variable it reads every address it may carry an unencrypted request to from.
pub const THIS_MACHINE: &str = "LINE_THIS_MACHINE";

/// The variable it reads the one address from whose word on who asked it takes, which is the
/// guard's.
pub const GUARD: &str = "LINE_GUARD";

/// The variable it reads the port it answers unencrypted on from.
pub const PORT: &str = "LINE_PORT";

/// The variable it reads the port it answers over TLS on from.
pub const TLS_PORT: &str = "LINE_TLS_PORT";

/// The variable it reads the path of the certificate it presents from.
pub const CERTIFICATE: &str = "LINE_CERTIFICATE";

/// The memory it is held to, in MiB: what its connections may hold between them, with what
/// [`KERNEL`] lets the kernel hold of each.
pub const MEMORY_MIB: u32 = 160;

/// What the kernel of its own network is set to, in bytes: the least, the usual and the most
/// it holds of a connection in each direction. The line starts only where the most is this.
pub const KERNEL: [(&str, &str); 2] = [
    ("net.ipv4.tcp_rmem", "4096 131072 2097152"),
    ("net.ipv4.tcp_wmem", "4096 16384 2097152"),
];

/// How long, in seconds, a failing check does not count against it once it starts.
const STARTING_S: u32 = 5;

/// Where the line carries requests to, and what it answers on in the server's place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// The server's address as a container reaches it, its base URL included.
    pub address: String,
    /// The SHA-256 of the server's certificate the operator agreed to, where they did.
    #[serde(default)]
    pub certificate_sha256: Option<String>,
    /// Every address of this machine that address was proved to stand for: none where the
    /// server is on another.
    #[serde(default)]
    pub this_machine: Vec<IpAddr>,
    /// The port the services beside it ask the server on, unencrypted.
    pub port: u16,
    /// The port they ask it on over TLS.
    pub tls_port: u16,
}

impl Line {
    /// What it is run with.
    #[must_use]
    pub fn command() -> Vec<String> {
        vec![RUN.to_owned()]
    }

    /// How the engine tells it is up: whether the line answers, whatever the server does.
    #[must_use]
    pub fn checked() -> Checked {
        Checked {
            command: ["/egress", RUN, "health"].map(str::to_owned).to_vec(),
            start_s: STARTING_S,
        }
    }

    /// The environment it is handed, presenting the certificate at `certificate` inside its
    /// container, `guard` being the address the guard asks it from where one stands before it.
    #[must_use]
    pub fn handed(&self, certificate: String, guard: Option<Ipv4Addr>) -> BTreeMap<String, Value> {
        let machine: Vec<String> = self.this_machine.iter().map(ToString::to_string).collect();
        [
            (ADDRESS, self.address.clone()),
            (THIS_MACHINE, machine.join(",")),
            (PORT, self.port.to_string()),
            (TLS_PORT, self.tls_port.to_string()),
            (CERTIFICATE, certificate),
        ]
        .into_iter()
        .chain(
            self.certificate_sha256
                .clone()
                .map(|pinned| (CERTIFICATE_SHA256, pinned)),
        )
        .chain(guard.map(|guard| (GUARD, guard.to_string())))
        .map(|(name, value)| (name.to_owned(), Value::Constant(Constant::Text(value))))
        .collect()
    }

    /// Whether its address names this machine as a container does.
    #[must_use]
    pub fn reaches_host(&self) -> bool {
        url::Url::parse(&self.address)
            .is_ok_and(|url| url.host_str() == Some(crate::notify::events::HOST))
    }
}
