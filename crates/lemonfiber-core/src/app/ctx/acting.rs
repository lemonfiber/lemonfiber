//! What a context carries for the one act it is handed to: the name of the work, and the
//! images that act waits for no more.

use std::future::Future;
use std::sync::Arc;

use super::Ctx;
use crate::app::engine::registry::Fetching;
use crate::app::engine::Claim;
use crate::config::REACH_REGISTRY_KEY;

impl Ctx {
    /// The same context, doing the work an accepting reply named `job`.
    #[must_use]
    pub fn as_job(mut self, job: &str) -> Self {
        self.job = Some(job.to_owned());
        self
    }

    /// The same context for one act of its own, which has given up no image and has
    /// the listener served with nothing yet.
    pub(crate) fn acting(&self) -> Arc<Self> {
        let mut acting = self.clone();
        acting.given_up = Arc::default();
        acting.act = Arc::default();
        Arc::new(acting)
    }

    /// The same context for what is carried out while `claim` holds the stack.
    pub(crate) fn holding(&self, claim: &Claim) -> Arc<Self> {
        let mut holding = self.clone();
        holding.going = claim.going().or(holding.going);
        Arc::new(holding)
    }

    /// Say that a step of what this run does is finished, to whoever waits for the stack it
    /// holds; nothing where it holds none.
    pub(crate) async fn went_on(&self) {
        if let Some(going) = &self.going {
            going.went_on().await;
        }
    }

    /// What `step` comes to, said finished as [`Self::went_on`] says it.
    pub(crate) async fn step<T>(&self, step: impl Future<Output = T>) -> T {
        let came = step.await;
        self.went_on().await;
        came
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
