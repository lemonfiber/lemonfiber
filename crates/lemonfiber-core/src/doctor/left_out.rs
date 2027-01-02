//! Whether a start left a service out, or as it was without its change, since files could not
//! be carried over.

use std::sync::Arc;

use async_trait::async_trait;

use super::waiting::Holds;
use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::app::project::left_out::standing;
use crate::error::codes::stack::SERVICE_LEFT_OUT;
use crate::error::{Problem, Remedy};
use crate::model::LeftOut;

/// The name this check and anything answering it share.
const CHECK: &str = "services.left-out";

/// The heading an operator reads this under.
const TITLE: &str = "Services the last start left out or as they were";

/// Names each service a start left out for as long as that holds.
pub(crate) struct LeftOutCheck {
    /// The machine asked.
    ctx: Ctx,
    /// Where the services that wait for the operator are read.
    holding: Arc<dyn Holds>,
}

impl LeftOutCheck {
    /// A check of the machine `ctx` is, where `holding` says which services wait for the
    /// operator.
    #[must_use]
    pub(crate) fn new(ctx: Ctx, holding: Arc<dyn Holds>) -> Self {
        Self { ctx, holding }
    }
}

#[async_trait]
impl Check for LeftOutCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        found(&self.ctx, &self.holding).await
    }
}

/// What is found of what the last start on the machine `ctx` is left out.
async fn found(ctx: &Ctx, holding: &Arc<dyn Holds>) -> Vec<Finding> {
    let waiting = holding.waiting().await.unwrap_or_default();
    let verdict = match standing(ctx, &waiting).await {
        Ok(left) if left.is_empty() => Verdict::Pass { note: None },
        Ok(left) => Verdict::Warn(problem(&left)),
        Err(why) => Verdict::Unverified {
            reason: format!(
                "what the last start left out could not be read: {}",
                why.summary
            ),
            remedy: Remedy::new("Start the container engine, then check again"),
        },
    };
    vec![Finding::in_category(
        Category::Services,
        CHECK,
        TITLE,
        verdict,
    )]
}

/// What is said of `left`.
fn problem(left: &[LeftOut]) -> Problem {
    let named: Vec<&str> = left.iter().map(|one| one.service.as_str()).collect();
    let said: Vec<String> = left.iter().map(LeftOut::said).collect();
    Problem::declared(
        SERVICE_LEFT_OUT,
        format!("Left out, or left as they were: {}", named.join(", ")),
    )
    .with_detail(said.join(". "))
}

#[cfg(test)]
mod tests;
