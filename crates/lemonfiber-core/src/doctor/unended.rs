//! Whether something of an operation that was stopped may still work on the stack.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::engine::lock::{left, left_running};
use crate::app::Ctx;
use crate::error::codes::life::ALREADY_WORKING;
use crate::error::{Problem, Remedy};

/// The name this check and anything answering it share.
const CHECK: &str = "services.stopped-operation";

/// The heading an operator reads this under.
const TITLE: &str = "What a stopped operation left running";

/// Asks this machine for each process the claim on the stack says may still run.
pub(crate) struct UnendedCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl UnendedCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    /// What asking came to.
    async fn verdict(&self) -> Verdict {
        let standing = left_running(&self.ctx).await;
        if standing.is_empty() {
            return Verdict::Pass { note: None };
        }
        Verdict::Warn(Problem::new(
            ALREADY_WORKING,
            format!(
                "Something of a stopped operation may still run: {}",
                left::listed(&standing)
            ),
            "The next operation on the stack waits until it has ended, since both would work on \
             the same containers.",
            Remedy::new("End it on this machine or wait until it has ended"),
        ))
    }
}

#[async_trait]
impl Check for UnendedCheck {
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
