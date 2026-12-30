//! Which container engine a run is pointed at, and how it came to be that one.
//!
//! Vocabulary rather than resolution. Reading Docker's own files to find out which
//! context is current is filesystem work and lives in the adapter; what a resolved
//! answer *is*, and what may be said about it, is decided here — where a test can
//! drive every endpoint shape without a daemon, a home directory or a network.
//!
//! One value answers for the whole run. The Engine API is reached by building a
//! client from it and Compose is driven by passing it as `--host`, so the two
//! cannot be pointed at different machines by anything short of constructing a
//! second one — which is the failure this type exists to make visible. Sending the
//! reads to one daemon and the writes to another is worse than refusing the remote
//! case outright, because the operator is shown a stack that is not the one they
//! are changing.

use super::{Destination, Failure};
use lemonfiber_error::withheld::without_credentials;
use lemonfiber_platform::host::{HostOs, HOST_OS};

/// The context name Docker gives the machine's own defaults.
///
/// Named explicitly because it is not merely one context among others: selecting it
/// stops the search rather than continuing it, so an operator who sets it is asking
/// for the local daemon and must not be given whatever a configuration file still
/// remembers.
pub const DEFAULT_CONTEXT: &str = "default";

/// Where the engine a run operates is listening.
///
/// The endpoint is kept whole: the Docker command line takes it as one argument, a
/// refusal quotes it, and an `ssh://` one is read into its [`Destination`] where it is
/// refused or reached.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Reach {
    /// Whatever this machine's own conventions say, which is the ordinary case.
    #[default]
    Local,
    /// A socket on this machine's filesystem.
    Socket(String),
    /// A named pipe on this machine, which is how the engine listens on Windows.
    Pipe(String),
    /// A daemon answering over TCP.
    Tcp(String),
    /// A daemon reached through the system `ssh`, which is how a laptop reaches a server.
    Ssh(String),
    /// An endpoint this build cannot drive, kept whole so the refusal names it.
    ///
    /// A scheme nothing here speaks, and a TCP endpoint the operator has asked to
    /// be verified with TLS — this build carries no certificate handling for the
    /// engine, and connecting in the clear to a socket expecting TLS would be a
    /// confusing transport error rather than the plain refusal it deserves.
    Beyond(String),
    /// A context was named and Docker records no endpoint under that name.
    ///
    /// Its own answer rather than a quiet fall back to this machine's daemon. A
    /// mistyped context that silently became the local engine is how an operator
    /// comes to stop the wrong stack while reading the right one.
    Missing(String),
}

/// How a run came to be pointed at the engine it is pointed at.
///
/// Carried because the two remote paths are told apart by nothing else, and an
/// operator who did not realise a context was in force is owed the name of the
/// thing that set it: a shell variable is something they can see, and a context
/// recorded in a configuration file months ago is not.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Origin {
    /// Nothing said otherwise, so this machine's own daemon.
    #[default]
    Defaults,
    /// `DOCKER_HOST` named the endpoint outright.
    Variable,
    /// A named Docker context, whether the environment or the configuration chose it.
    Context(String),
    /// A named Docker context, where this run is root's and the configuration it was read from
    /// is somebody else's.
    Theirs {
        /// The context's name.
        context: String,
        /// The configuration directory it was read from.
        kept: String,
    },
}

/// The engine this run talks to, and how it was chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Target {
    /// Where the engine is listening.
    pub reach: Reach,
    /// How this run came to be pointed there.
    pub origin: Origin,
}

impl Target {
    /// This machine's own daemon, reached however this machine says.
    #[must_use]
    pub fn local() -> Self {
        Self::default()
    }

    /// The engine at this endpoint, chosen this way.
    ///
    /// An endpoint that is empty or only whitespace is nothing said, which is the
    /// local daemon — a shell that exports an empty `DOCKER_HOST` has not asked for
    /// a remote one, and treating it as an endpoint it could not read would refuse a
    /// machine that is working perfectly.
    #[must_use]
    pub fn at(endpoint: &str, origin: Origin) -> Self {
        let said = endpoint.trim();
        if said.is_empty() {
            return Self::local();
        }
        Self {
            reach: reach(said),
            origin,
        }
    }

    /// A socket this run was pointed at directly.
    ///
    /// The seam a test points the adapter at an engine it wrote itself through, and
    /// the shape `DOCKER_HOST=unix://…` resolves to.
    #[must_use]
    pub fn socket(path: &str) -> Self {
        Self {
            reach: Reach::Socket(qualified(path)),
            origin: Origin::Variable,
        }
    }

    /// Whether this run is operating a daemon that is not this machine's.
    ///
    /// A socket is not remote however it was named: it is a path on this filesystem,
    /// so the stack's own paths resolve where the operator is sitting and nothing
    /// about the remote trap applies.
    #[must_use]
    pub fn is_remote(&self) -> bool {
        !matches!(self.reach, Reach::Local | Reach::Socket(_) | Reach::Pipe(_))
    }

    /// The Docker command line's first words, naming the endpoint where one was chosen.
    #[must_use]
    pub fn command(&self) -> Vec<String> {
        let mut argv = vec!["docker".to_owned()];
        if let Some(endpoint) = self.endpoint() {
            argv.extend(["--host".to_owned(), endpoint.to_owned()]);
        }
        argv
    }

    /// The endpoint, as both the client library and the Docker command line take it.
    ///
    /// `None` where nothing was chosen, which is the one case that must stay silent:
    /// passing a guessed endpoint to Compose would override a machine's own
    /// conventions with this build's idea of them.
    #[must_use]
    pub fn endpoint(&self) -> Option<&str> {
        match &self.reach {
            Reach::Local | Reach::Missing(_) => None,
            Reach::Socket(url)
            | Reach::Pipe(url)
            | Reach::Tcp(url)
            | Reach::Ssh(url)
            | Reach::Beyond(url) => Some(url),
        }
    }

    /// Why nothing may be done against this engine, where nothing may.
    ///
    /// The one question both halves of the run ask before they act, so that an
    /// endpoint the reads cannot use can never become one the writes do. Answering
    /// it in two places would be two opinions about the same value, and the
    /// disagreement would not surface until something had already been changed on a
    /// machine nobody was looking at.
    ///
    /// `None` for every endpoint that can be driven, which is the ordinary case.
    #[must_use]
    pub fn refusal(&self) -> Option<Failure> {
        self.refused_on(HOST_OS)
    }

    /// Why nothing may be done against this engine from a build for `host`: a socket
    /// where the engine listens on a named pipe, and a named pipe where it listens on a
    /// socket, are each an endpoint that build has no transport for.
    #[must_use]
    pub fn refused_on(&self, host: HostOs) -> Option<Failure> {
        let piped = host.engine_listens_on_a_pipe();
        match &self.reach {
            Reach::Beyond(endpoint) => Some(unsupported(endpoint)),
            Reach::Socket(endpoint) if piped => Some(unsupported(endpoint)),
            Reach::Pipe(endpoint) if !piped => Some(unsupported(endpoint)),
            Reach::Missing(name) => Some(Failure::NoSuchContext { name: name.clone() }),
            Reach::Ssh(endpoint) => Destination::within(endpoint).err(),
            Reach::Local | Reach::Socket(_) | Reach::Pipe(_) | Reach::Tcp(_) => None,
        }
    }

    /// The context Docker was asked for and does not have, where that is what happened.
    #[must_use]
    pub fn missing(name: &str) -> Self {
        Self {
            reach: Reach::Missing(name.to_owned()),
            origin: Origin::Context(name.to_owned()),
        }
    }

    /// The host being operated on, as it may be shown.
    ///
    /// `None` for a local run, because there is nothing an operator could mistake:
    /// naming this machine on every line would be noise, and the requirement is
    /// about the case where a command reaches somewhere else.
    ///
    /// Withheld through the same rule every other quoted value passes through. An
    /// endpoint is a URL and a URL may carry a password in front of its host and a
    /// token in its query, so a name printed under every command is exactly the
    /// wrong place to reproduce one.
    #[must_use]
    pub fn host(&self) -> Option<String> {
        if !self.is_remote() {
            return None;
        }
        self.endpoint().map(named)
    }

    /// Which engine root talks to and whose configuration chose it, where that is somebody
    /// else's.
    #[must_use]
    pub fn chosen_for_root(&self) -> Option<String> {
        let Origin::Theirs { context, kept } = &self.origin else {
            return None;
        };
        let engine = self
            .endpoint()
            .map_or_else(|| "no engine it can find".to_owned(), named);
        Some(format!(
            "This run is root's and talks to {engine}, because the Docker context {context} \
             in {kept} says so, which is not root's configuration"
        ))
    }

    /// The context whose name put this run where it is, where a context did.
    #[must_use]
    pub fn context(&self) -> Option<&str> {
        match &self.origin {
            Origin::Context(name) | Origin::Theirs { context: name, .. } => Some(name),
            Origin::Defaults | Origin::Variable => None,
        }
    }
}

/// Which endpoint a URL names, decided from its scheme alone.
///
/// The scheme is the whole of the question. What follows it belongs to the client
/// that will connect, and a second parser here would be a second opinion about
/// somebody else's address — wrong in exactly the cases nobody tests.
fn reach(endpoint: &str) -> Reach {
    let scheme = endpoint.split_once("://").map(|(scheme, _)| scheme);
    match scheme {
        Some("unix") => Reach::Socket(endpoint.to_owned()),
        Some("npipe") => Reach::Pipe(endpoint.to_owned()),
        Some("tcp" | "http") => Reach::Tcp(endpoint.to_owned()),
        Some("ssh") => Reach::Ssh(endpoint.to_owned()),
        // A bare path is how `DOCKER_HOST` is sometimes written, and it means a
        // socket. Qualified here so everything downstream sees one shape.
        None if endpoint.starts_with('/') => Reach::Socket(qualified(endpoint)),
        Some(_) | None => Reach::Beyond(endpoint.to_owned()),
    }
}

/// A socket path written the way every consumer of one expects it.
fn qualified(path: &str) -> String {
    if path.contains("://") {
        return path.to_owned();
    }
    format!("unix://{path}")
}

/// The refusal of an endpoint this build has no transport for.
fn unsupported(endpoint: &str) -> Failure {
    Failure::Unsupported {
        endpoint: named(endpoint),
    }
}

/// The endpoint as it may be shown, with anything a credential rides in taken out.
fn named(endpoint: &str) -> String {
    without_credentials(endpoint)
}

/// Which of the three ways of naming an engine won.
///
/// Docker's own order, stated once so nothing has to reconstruct it: the variable
/// beats the environment's context, which beats the one a configuration file
/// remembers. Kept apart from the reading of those values because the order is the
/// part that can be wrong, and it is the part a test can hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Nothing chose anything; this machine's own daemon.
    Defaults,
    /// An endpoint, named outright.
    Endpoint(String),
    /// A context, to be looked up by name.
    Named(String),
}

/// Which of the three ways of naming an engine applies, given what was found.
///
/// `current` is the context a configuration file records, which is the weakest of
/// the three and the one an operator is least likely to remember setting.
///
/// A context named `default` ends the search rather than continuing it. It means
/// the machine's own daemon, and falling through to the configuration file would
/// take an operator who explicitly asked for local and hand them a remote host.
#[must_use]
pub fn chosen(host: Option<&str>, context: Option<&str>, current: Option<&str>) -> Choice {
    if let Some(endpoint) = said(host) {
        return Choice::Endpoint(endpoint.to_owned());
    }
    if let Some(name) = said(context) {
        return named_or_default(name);
    }
    said(current).map_or(Choice::Defaults, named_or_default)
}

/// A context name as a choice, with the local one read as no choice at all.
fn named_or_default(name: &str) -> Choice {
    if name == DEFAULT_CONTEXT {
        Choice::Defaults
    } else {
        Choice::Named(name.to_owned())
    }
}

/// A value that says something, which an unset or empty variable does not.
fn said(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|said| !said.is_empty())
}

#[cfg(test)]
mod tests;
