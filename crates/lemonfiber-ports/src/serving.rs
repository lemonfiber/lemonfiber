//! Serving an image as its service runs, in a container of its own on a network of its
//! own, so that it can be asked over the loopback interface and then taken away.
//!
//! Every container this starts is new, from the image the caller names by digest, never
//! a pulled image, on a network nothing else joins, with its one port published on the
//! loopback interface alone, and removed with its network whatever it came to.

use std::path::PathBuf;

use async_trait::async_trait;

use crate::program::Unran;

pub use lemonfiber_manifest::container::{Checked, INTERVAL_S, RETRIES, RUN_S};

/// The options a scratch path is mounted under, so whoever the container runs as writes in it.
/// The engine gives a path the image lacks this mode at the first start alone, and at every
/// later one the mode of the directory it made for the mount, which is root's.
pub const SCRATCH: &str = "mode=1777";

/// One service, as the caller settled it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Serve {
    /// The image, as `image@sha256:…`.
    pub image: String,
    /// Its whole environment, as `NAME=value`.
    pub env: Vec<String>,
    /// The arguments its image's own program is started with, or none for the image's
    /// own.
    pub command: Vec<String>,
    /// Who it runs as, as `uid:gid`, or nothing for the image's own choice.
    pub user: Option<String>,
    /// What it may not gain once started.
    pub security_opt: Vec<String>,
    /// The kernel capabilities it starts without.
    pub cap_drop: Vec<String>,
    /// The kernel capabilities it is given back.
    pub cap_add: Vec<String>,
    /// How many processes it may hold.
    pub pids_limit: i64,
    /// Whether its root filesystem is read-only.
    pub read_only: bool,
    /// Its memory ceiling in bytes, where it has one.
    pub memory: Option<i64>,
    /// Each device on the engine's machine passed into it, as `host:container`.
    pub devices: Vec<String>,
    /// Each directory on the engine's machine mounted into it.
    pub binds: Vec<Bound>,
    /// Each scratch path it holds in memory.
    pub tmpfs: Vec<String>,
    /// The port it answers on inside its network, published on the loopback interface
    /// at a port the engine chooses.
    pub listens: Option<u16>,
    /// The port it speaks its contracts on inside its network where that is not
    /// [`Self::listens`], published on the loopback interface at a port the engine
    /// chooses.
    pub contract: Option<u16>,
    /// The name it and every other container on its network reach it by: its service id,
    /// as on the stack's network.
    pub alias: String,
    /// Each name it resolves to the machine lemonfiber runs on, where a stand-in answers.
    pub reaching: Vec<String>,
    /// Each port a container running inside its network namespace answers on, published
    /// on the loopback interface at a port the engine chooses.
    pub holds: Vec<u16>,
    /// Whether, served beside another, it runs inside that one's network namespace with
    /// none of its own, its ports published by that one.
    pub inside: bool,
    /// The command the engine runs inside it as its own health check, as written and with
    /// no shell, where its health is one.
    pub checked: Option<Checked>,
    /// Each DNS search domain a name it asks for is resolved under, or the engine's own
    /// where none is named.
    pub dns_search: Vec<String>,
}

/// A network made for one recording, with nothing on it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// Its name.
    pub name: String,
    /// Its subnet, as an address and a prefix length joined by `/`.
    pub subnet: String,
    /// The address the engine routes it through.
    pub gateway: String,
    /// The name, kernel version and operating system the engine reports for the machine
    /// it runs on.
    pub machine: Vec<String>,
}

/// What lemonfiber answers itself while it serves, at a port on its own machine that the
/// containers it serves reach by a name in [`Serve::reaching`], and nothing else reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandIn {
    /// The port it answers on, or `0` for one the machine chooses.
    pub port: u16,
    /// The certificate it answers over TLS with, where it answers over TLS.
    pub tls: Option<Tls>,
    /// What it answers, as one host whatever name it is asked by, or as each of several
    /// hosts sharing its port by the name it is asked by.
    pub hosts: Hosts,
}

impl StandIn {
    /// The host answering a question asked for `name`: the one host whatever it is asked
    /// by, or the named host whose name is `name`, or that is written `*.<suffix>` where
    /// `name` is one label beneath that suffix, matched without regard to case, and none
    /// where no name is asked or no host is named so.
    #[must_use]
    pub fn answering(&self, name: Option<&str>) -> Option<&Host> {
        match &self.hosts {
            Hosts::Any(host) => Some(host),
            Hosts::Named(named) => name.and_then(|name| {
                named
                    .iter()
                    .find(|(named, _)| {
                        lemonfiber_manifest::container::egressed::stands_for(named, name)
                    })
                    .map(|(_, host)| host)
            }),
        }
    }
}

/// Whom a stand-in answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hosts {
    /// One host, whatever name it is asked by.
    Any(Host),
    /// Each host sharing the port, by the name it is asked by: over TLS the name the
    /// connection is opened for, otherwise the request's `Host` header. A question asked
    /// for a name none of them holds is answered by none.
    Named(Vec<(String, Host)>),
}

/// What one host a stand-in answers says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Host {
    /// Each header every answer carries, as a name and its value.
    pub headers: Vec<(String, String)>,
    /// Each question it answers; any other is refused.
    pub answers: Vec<Said>,
}

/// A certificate and its private key, as DER.
#[derive(Clone, PartialEq, Eq)]
pub struct Tls {
    /// The certificate.
    pub certificate: Vec<u8>,
    /// Its private key, PKCS #8.
    pub key: Vec<u8>,
}

impl std::fmt::Debug for Tls {
    /// Nothing but that it is one: the key is the one thing here that must not be printed.
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        into.debug_struct("Tls").finish_non_exhaustive()
    }
}

/// One question a stand-in answers, and what it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The method it is asked with.
    pub method: String,
    /// The path it is asked at, matched without regard to case.
    pub path: String,
    /// A query parameter it is asked with and the value it holds, where one names what is
    /// asked at that path.
    pub query: Option<(String, String)>,
    /// The status it answers with.
    pub status: u16,
    /// What it answers, where the answer has a body.
    pub body: Option<Body>,
}

/// What a stand-in answers in a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// JSON text, each `{query:<name>}` in it the value the query parameter `<name>` held
    /// the last time a request to the host carried it, and empty where none has; answered
    /// as `application/json` where the host names no `Content-Type` of its own.
    Json(String),
    /// Text answered as it is written, under the `Content-Type` the host names.
    Text(String),
}

impl Body {
    /// What it holds, as it is written.
    #[must_use]
    pub fn written(&self) -> &str {
        match self {
            Self::Json(text) | Self::Text(text) => text,
        }
    }
}

impl Said {
    /// `body`, JSON text, answered with `200` to `method` at `path`.
    #[must_use]
    pub fn json(method: &str, path: &str, body: String) -> Self {
        Self {
            method: method.to_owned(),
            path: path.to_owned(),
            query: None,
            status: 200,
            body: Some(Body::Json(body)),
        }
    }

    /// `204` and no body, answered to `method` at `path`.
    #[must_use]
    pub fn empty(method: &str, path: &str) -> Self {
        Self {
            method: method.to_owned(),
            path: path.to_owned(),
            query: None,
            status: 204,
            body: None,
        }
    }
}

/// One request a stand-in was asked, as it heard it, and what it answered.
#[derive(Clone, PartialEq, Eq)]
pub struct Asked {
    /// The host it was asked for, by the name a connection over TLS was opened for or the
    /// `Host` header of one in the clear, where it named one.
    pub host: Option<String>,
    /// The method it was asked with.
    pub method: String,
    /// The path it was asked at, without its query.
    pub path: String,
    /// Its query as it was written, empty where it had none.
    pub query: String,
    /// What its `Accept` header held, where it carried one.
    pub accept: Option<String>,
    /// The status it was answered with, or none where it asked for a host the stand-in
    /// does not answer and was closed unanswered.
    pub status: Option<u16>,
}

impl std::fmt::Debug for Asked {
    /// Everything but its query, whose values a credential can be among.
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        into.debug_struct("Asked")
            .field("host", &self.host)
            .field("method", &self.method)
            .field("path", &self.path)
            .field("accept", &self.accept)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

/// A stand-in answering, which stops answering when it is dropped.
pub trait Answering: Send + Sync {
    /// The port it answers on.
    fn port(&self) -> u16;

    /// Each request it was asked, oldest first, as many of the last as it keeps.
    fn asked(&self) -> Vec<Asked>;
}

/// A directory on the engine's machine, mounted at a path inside the container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    /// The directory mounted.
    pub source: PathBuf,
    /// Where it lands inside the container.
    pub target: String,
    /// Whether the container may only read it.
    pub read_only: bool,
}

/// A service being served.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// The container's id.
    pub container: String,
    /// The network it alone is on.
    pub network: String,
    /// The name it knows itself by.
    pub hostname: String,
    /// Every address it holds on its network.
    pub addresses: Vec<String>,
    /// The name, kernel version and operating system the engine reports for the machine
    /// it runs on.
    pub machine: Vec<String>,
    /// Where the loopback interface reaches the port it listens on, where it has one.
    pub port: Option<u16>,
    /// Where the loopback interface reaches the port it speaks its contracts on, where
    /// it was served with one apart from where it listens.
    pub contract: Option<u16>,
}

/// How a container stands, as the engine reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Running, with a health check of its own that has not passed yet.
    Starting,
    /// Running, its own health check passing.
    Healthy,
    /// Running, its own health check failing.
    Unhealthy,
    /// Running, with no health check of its own.
    Running,
    /// No longer running, having exited with this status.
    Exited(i64),
}

/// Serves an image as its service runs.
#[async_trait]
pub trait Serving: Send + Sync {
    /// Create a network and a container on it for `serve`, and start it.
    ///
    /// # Errors
    ///
    /// [`Unran`] where the engine cannot be reached, will not say what machine it runs
    /// on, does not hold the image, or refuses the network or the container; nothing is
    /// left behind in any of them.
    async fn serve(&self, serve: &Serve) -> Result<Served, Unran>;

    /// Create a network of its own, with nothing on it, and say what the engine made it.
    ///
    /// # Errors
    ///
    /// [`Unran`] where the engine cannot be reached, will not say what machine it runs
    /// on, refuses the network or names no subnet and gateway for it; nothing is left
    /// behind.
    async fn network(&self) -> Result<Network, Unran>;

    /// Create a container for `serve` on `network`, and start it.
    ///
    /// # Errors
    ///
    /// [`Unran`] where the engine cannot be reached, does not hold the image, or refuses
    /// the container; no container is left behind.
    async fn on(&self, network: &Network, serve: &Serve) -> Result<Served, Unran>;

    /// Take `network` off the engine, once nothing is on it.
    async fn network_removed(&self, network: &Network);

    /// Create a container for `serve` on the network `served` is on, and start it.
    ///
    /// # Errors
    ///
    /// [`Unran`] where the engine cannot be reached, does not hold the image, or refuses
    /// the container; nothing is left behind in any of the three.
    async fn beside(&self, served: &Served, serve: &Serve) -> Result<Served, Unran>;

    /// How the container stands now.
    ///
    /// # Errors
    ///
    /// [`Unran`] where the engine cannot be reached or no longer holds the container.
    async fn standing(&self, served: &Served) -> Result<Standing, Unran>;

    /// The last `lines` lines it wrote, standard output and standard error together,
    /// or nothing where the engine will not say.
    async fn log(&self, served: &Served, lines: usize) -> String;

    /// What the last run of its own health check wrote, or nothing where it has none or
    /// the engine will not say.
    async fn checked(&self, served: &Served) -> String;

    /// Take the container off the engine, and its network once nothing else is on it.
    async fn removed(&self, served: &Served);

    /// Answer `stand_in` on this machine, at the one address the containers this serves
    /// reach it by, until what this returns is dropped.
    ///
    /// # Errors
    ///
    /// [`Unran`] where the engine cannot be reached or will not say where its containers
    /// reach this machine, or the port there cannot be taken.
    async fn stand_in(&self, stand_in: &StandIn) -> Result<Box<dyn Answering>, Unran>;
}
