//! Reading and writing a service's own directories with the owner and mode of each file.

use std::io::{Read, Write};
use std::path::PathBuf;

use async_trait::async_trait;
use thiserror::Error;

use super::Failure;

/// The name every directory handed over lies under inside the archive, each beneath the
/// number of its place in the list it was asked for in.
pub const TREES: &str = "trees";

/// What a container made to reach a service's directories is called by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// The Compose project the service runs in.
    pub project: String,
    /// The service whose directories are reached.
    pub service: String,
}

/// Why a service's directories were not read or written.
#[derive(Debug, Error)]
pub enum Unmoved {
    /// The engine could not be reached, or refused.
    #[error(transparent)]
    Engine(#[from] Failure),
    /// What was handed over could not be read or made on this machine.
    #[error("{reason}")]
    Here {
        /// This machine's own words.
        reason: String,
    },
}

/// What reads the archive the engine hands over.
pub type Taking = Box<dyn FnOnce(&mut dyn Read) -> std::io::Result<()> + Send>;

/// What writes the archive the engine unpacks.
pub type Giving = Box<dyn FnOnce(&mut dyn Write) -> std::io::Result<()> + Send>;

/// A service's directories, read and written as an archive the engine makes and unpacks for
/// a container that is created to reach them and never started.
#[async_trait]
pub trait Trees: Send + Sync {
    /// Hand `taking` the archive of each directory of `trees`, reached read-only.
    ///
    /// # Errors
    ///
    /// Returns [`Unmoved`] where the engine cannot be reached or refuses, where one of
    /// `trees` is not there, and where `taking` fails.
    async fn read(&self, owner: &Owner, trees: &[PathBuf], taking: Taking) -> Result<(), Unmoved>;

    /// Unpack the archive `giving` writes over `trees`, each file and directory with the
    /// owner and mode the archive gives it.
    ///
    /// # Errors
    ///
    /// Returns [`Unmoved`] where the engine cannot be reached or refuses, where one of
    /// `trees` is not there, and where `giving` fails.
    async fn write(&self, owner: &Owner, trees: &[PathBuf], giving: Giving) -> Result<(), Unmoved>;

    /// Remove every container an interrupted copy of `project` left.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where the engine cannot be reached or refuses.
    async fn swept(&self, project: &str) -> Result<(), Failure>;
}
