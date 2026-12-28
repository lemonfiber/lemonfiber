//! Whether each running service the project places behind a fence runs behind it, read from
//! the engine: in the network of its fence's container, with that container running.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::project::outside::outside;
use crate::error::codes::stack::OUTSIDE_FENCE;
use crate::error::{Problem, Remedy};
use crate::ports::docker::Engine;

/// The name this check and anything answering it share.
const CHECK: &str = "services.outside-fence";

/// The heading an operator reads this under.
const TITLE: &str = "Services running outside their fence";

/// Asks the engine where each fenced service runs.
pub(crate) struct UnfencedCheck {
    /// Where the project's containers are read.
    engine: Arc<dyn Engine>,
    /// The project.
    project: String,
    /// Each service the project places behind a fence.
    fenced: Vec<String>,
}

impl UnfencedCheck {
    /// A check over the services `fenced` of `project`, read through `engine`.
    #[must_use]
    pub(crate) fn new(engine: Arc<dyn Engine>, project: String, fenced: Vec<String>) -> Self {
        Self {
            engine,
            project,
            fenced,
        }
    }

    /// What reading the engine came to.
    async fn verdict(&self) -> Verdict {
        if self.fenced.is_empty() {
            return Verdict::Skipped {
                reason: "no service runs behind a fence".to_owned(),
            };
        }
        let Ok(containers) = self.engine.list(&self.project).await else {
            return Verdict::Unverified {
                reason: "the engine did not say where each service runs, so whether one runs \
                         outside its fence is not known"
                    .to_owned(),
                remedy: Remedy::new("Start the container engine, then check again"),
            };
        };
        let mut outside = outside(&containers, &self.fenced);
        if outside.is_empty() {
            return Verdict::Pass { note: None };
        }
        outside.sort_unstable();
        Verdict::Fail(Problem::declared(
            OUTSIDE_FENCE,
            format!("Running outside their fence: {}", outside.join(", ")),
        ))
    }
}

#[async_trait]
impl Check for UnfencedCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            self.verdict().await,
        )]
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: crate::origin::Origin::Bundled,
        })
    }
}

#[cfg(test)]
mod tests;
