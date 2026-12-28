//! Whether the engine holds a container of the project of a service neither the project nor
//! the operator's overlay declares, and what removes each.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::Ctx;
use crate::error::codes::stack::LEFT_OVER;
use crate::error::{Problem, Remedy};
use crate::topology::Topology;

/// The name this check and anything answering it share.
const CHECK: &str = "services.left-over";

/// The heading an operator reads this under.
const TITLE: &str = "Containers of services the stack no longer has";

/// Asks the engine for each container of a service nothing declares.
pub(crate) struct LeftOverCheck {
    /// The machine asked.
    ctx: Ctx,
    /// Where the project places each service.
    topology: Topology,
}

impl LeftOverCheck {
    /// A check of the machine `ctx` is, whose project places each service as `topology` does.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx, topology: Topology) -> Self {
        Self { ctx, topology }
    }

    /// What reading the engine came to.
    async fn verdict(&self) -> Verdict {
        let project = &self.ctx.settings.project;
        if self.ctx.seams.engine.list(project).await.is_err() {
            return Verdict::Unverified {
                reason: "the engine did not say which containers it holds, so whether one is \
                         left of a service the stack no longer has is not known"
                    .to_owned(),
                remedy: Remedy::new("Start the container engine, then check again"),
            };
        }
        let left = crate::app::project::strays(&self.ctx, &self.topology).await;
        if left.is_empty() {
            return Verdict::Pass { note: None };
        }
        let named: Vec<&str> = left.iter().map(|one| one.service.as_str()).collect();
        let mut problem = Problem::declared(
            LEFT_OVER,
            format!(
                "Left of services the stack no longer has: {}",
                named.join(", ")
            ),
        );
        for one in &left {
            problem = problem.or_try(
                Remedy::new(format!("Remove the container of {}", one.service))
                    .with_detail(one.remove.clone()),
            );
        }
        Verdict::Warn(problem)
    }
}

#[async_trait]
impl Check for LeftOverCheck {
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
