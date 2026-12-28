//! What a context carries for the one act it is handed to: the name of the work, and the
//! images that act waits for no more.

use std::sync::Arc;

use super::Ctx;
use crate::app::engine::registry::Fetching;
use crate::config::REACH_REGISTRY_KEY;

impl Ctx {
    /// The same context, doing the work an accepting reply named `job`.
    #[must_use]
    pub fn as_job(mut self, job: &str) -> Self {
        self.job = Some(job.to_owned());
        self
    }

    /// The same context for what an act does while it holds the stack, which claims it no
    /// second time.
    pub(crate) fn holding(&self) -> Self {
        Self {
            holds: true,
            ..self.clone()
        }
    }

    /// The same context for one act of its own, which has given up no image.
    pub(crate) fn acting(&self) -> Arc<Self> {
        let mut acting = self.clone();
        acting.given_up = Arc::default();
        Arc::new(acting)
    }

    /// What a one-off run is made again with where the engine could not fetch its image;
    /// nothing where this machine may reach no registry.
    pub(crate) fn fetching(&self) -> Option<Fetching<'_>> {
        self.settings
            .reaching
            .allows(REACH_REGISTRY_KEY)
            .then_some(Fetching {
                narrator: self.narrator.as_ref(),
                given_up: self.given_up.as_ref(),
            })
    }
}
