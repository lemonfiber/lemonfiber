//! Everything a run reaches the world through, in one place.
//!
//! The implementations of these live above the core, in a crate the core does not
//! depend on — which is what stops anything holding a context from manufacturing a
//! socket, and what keeps a container runtime and a TLS stack out of a crate that must
//! not be able to reach the network at all.
//!
//! A bundle rather than a longer argument list. They are always supplied together, and
//! a surface that had to name each one at every call would be a surface where adding
//! another is a change in sixty places — which is what adding the tenth would have been.
//!
//! It holds no policy. Which implementation each field carries is the surface's answer,
//! and the decisions taken over them — retrying a request, refusing one the operator's
//! settings forbid — are the core's, made above this.

use std::sync::Arc;

use crate::docker::{Engine, EngineVolumes, Images, Locations, Networks};
use crate::filesystem::{Confined, Eraser, Volume};
use crate::hosting::Host;
use crate::http::{Http, Sessions};
use crate::network::Interfaces;
use crate::nntp::Nntp;
use crate::occupancy::Occupancy;
use crate::process::Runner;
use crate::program::Program;
use crate::random::Random;
use crate::registry::Registry;
use crate::resolve::Resolver;
use crate::serving::Serving;
use crate::time::Clock;
use crate::FileSystem;

/// The seams a run reaches the outside world through.
#[derive(Clone)]
pub struct Seams {
    /// How programs are run.
    pub runner: Arc<dyn Runner>,
    /// How the engine is observed.
    pub engine: Arc<dyn Engine>,
    /// What time it is.
    pub clock: Arc<dyn Clock>,
    /// How files are read, written and removed.
    pub filesystem: Arc<dyn FileSystem>,
    /// How requests leave this machine.
    pub http: Arc<dyn Http>,
    /// Where a transport holding no session comes from, for each service a run asks in turn.
    pub sessions: Arc<dyn Sessions>,
    /// How a container registry is asked what it publishes.
    pub registry: Arc<dyn Registry>,
    /// How the engine is asked what it has pulled.
    pub images: Arc<dyn Images>,
    /// How the engine is asked which networks the project holds, and told to take one
    /// away.
    pub networks: Arc<dyn Networks>,
    /// How the engine is asked which volumes it keeps for a service, and how one is
    /// copied out.
    pub engine_volumes: Arc<dyn EngineVolumes>,
    /// How the engine is asked whether a path is on the machine it runs on.
    ///
    /// Apart from the engine for the reason the image listing is: one guard asks it
    /// and nothing else does, and it is the only reading of an engine that is about
    /// the machine under it rather than about the containers on it.
    pub locations: Arc<dyn Locations>,
    /// How a drive is asked what it holds.
    pub volume: Arc<dyn Volume>,
    /// How what this machine keeps is removed.
    pub eraser: Arc<dyn Eraser>,
    /// How a file a container can write is read and written by code that cannot wait.
    pub confined: Arc<dyn Confined>,
    /// How the disk is asked where it went.
    pub occupancy: Arc<dyn Occupancy>,
    /// How this machine is asked to keep something running.
    pub hosting: Arc<dyn Host>,
    /// Where unpredictable values come from.
    pub random: Arc<dyn Random>,
    /// How a Usenet provider is reached, which is a connection rather than a request.
    pub nntp: Arc<dyn Nntp>,
    /// How a name is asked which addresses it stands for.
    pub resolver: Arc<dyn Resolver>,
    /// How this machine is asked which addresses are its own.
    pub interfaces: Arc<dyn Interfaces>,
    /// How an image's own program is run once, in a container of its own.
    pub program: Arc<dyn Program>,
    /// How an image is served as its service runs, in a container of its own.
    pub serving: Arc<dyn Serving>,
}
