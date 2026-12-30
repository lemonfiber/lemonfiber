//! Putting a configuration back from a backup archive.
//!
//! Its own file beside the command that carries it, the way every other value a
//! command carries has one.

use super::super::{restore, Ctx, Outcome};
use crate::error::Problem;

/// Which archive to restore from, and what this run was given consent for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restoring {
    /// The archive to restore from, named the way the surface can name one.
    pub archive: restore::Kept,
    /// Whether re-pointing to this machine's data root was accepted.
    pub repoint: bool,
    /// How much of the restore this run was given consent for, and for which
    /// listing. Without a yes the archive is verified and its contents listed,
    /// and nothing is touched.
    pub consent: restore::Consent,
    /// The reading of what is lost for good that is agreed to, where no backup can first be made
    /// of what the restore replaces. An answer of its own that no other stands for.
    pub without_backup: Option<String>,
}

impl Restoring {
    /// What the archive would put back, or the putting back of it.
    ///
    /// # Errors
    ///
    /// Whatever [`restore::run`] refuses it with.
    pub(in crate::app) async fn run(self, ctx: &Ctx) -> Result<Outcome, Box<Problem>> {
        let consent = (&self.consent, self.without_backup.as_deref());
        restore::run(ctx, &self.archive, self.repoint, consent)
            .await
            .map(|done| Outcome::Restore(Box::new(done)))
    }
}
