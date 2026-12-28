//! The sockets the listener is served on, which only a run that has them can take.

use std::net::SocketAddr;

use async_trait::async_trait;
use thiserror::Error;

use crate::app::Ctx;
use crate::certificate::Kept;

/// Why an address could not be listened on.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Untaken {
    /// Something already listens there.
    #[error("another program holds {0}")]
    Held(SocketAddr),
    /// The address is not one of this machine's.
    #[error("{0} is not an address of this machine")]
    Elsewhere(SocketAddr),
    /// The operating system refused it, in its own words.
    #[error("{at} could not be listened on: {why}")]
    Refused {
        /// Where.
        at: SocketAddr,
        /// The operating system's words.
        why: String,
    },
}

/// The listener being served, which closes its port as it is dropped.
pub trait Listened: Send + Sync {}

/// What a run takes sockets with.
#[async_trait]
pub trait Listens: Send + Sync {
    /// Whether this run can serve at all.
    fn serves(&self) -> bool;

    /// Whether nothing listens at `at` and this machine could.
    ///
    /// # Errors
    ///
    /// Why it could not.
    async fn free(&self, at: SocketAddr) -> Result<(), Untaken>;

    /// Serve the listener for `ctx`'s stack at `at`, presenting `certificate`, until what
    /// this answers is dropped.
    ///
    /// # Errors
    ///
    /// Why it could not be listened on.
    async fn opened(
        &self,
        ctx: &Ctx,
        at: SocketAddr,
        certificate: &Kept,
    ) -> Result<Box<dyn Listened>, Untaken>;

    /// Whether what answers at `at` presents the certificate whose SHA-256 is `pin`.
    async fn presents(&self, at: SocketAddr, pin: &str) -> bool;
}

/// A run with no sockets of its own to serve it on.
pub struct Nowhere;

#[async_trait]
impl Listens for Nowhere {
    fn serves(&self) -> bool {
        false
    }

    async fn free(&self, _at: SocketAddr) -> Result<(), Untaken> {
        Ok(())
    }

    async fn opened(
        &self,
        _ctx: &Ctx,
        at: SocketAddr,
        _certificate: &Kept,
    ) -> Result<Box<dyn Listened>, Untaken> {
        Err(Untaken::Refused {
            at,
            why: "this run takes no socket".to_owned(),
        })
    }

    async fn presents(&self, _at: SocketAddr, _pin: &str) -> bool {
        false
    }
}
