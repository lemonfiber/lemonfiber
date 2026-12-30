//! Whether a plugin is asked nothing of a capability, since it answered outside that
//! contract, and what lets it answer again.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::error::codes::plugin::OUTSIDE_ITS_CONTRACT;
use crate::error::{Problem, Remedy};
use crate::plugin::Nonconforming;

/// The name this check and anything answering it share.
const CHECK: &str = "services.outside-contract";

/// The heading an operator reads this under.
const TITLE: &str = "Plugins asked nothing over a contract";

/// Reports each answer outside a contract kept against a plugin.
pub(crate) struct OutsideContractCheck {
    /// The machine whose record is read.
    ctx: Ctx,
}

impl OutsideContractCheck {
    /// A check of what is kept on the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for OutsideContractCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        read(&self.ctx)
    }
}

/// What the record kept on the machine `ctx` is comes to.
fn read(ctx: &Ctx) -> Vec<Finding> {
    match crate::app::plugins::conformance::held(ctx) {
        Ok(kept) => findings(&kept),
        Err(unread) => vec![found(Verdict::Fail(*unread))],
    }
}

/// One finding for each of `kept`, and a passing one where none is.
fn findings(kept: &[Nonconforming]) -> Vec<Finding> {
    if kept.is_empty() {
        return vec![found(Verdict::Pass { note: None })];
    }
    kept.iter()
        .map(|one| {
            found(Verdict::Fail(
                Problem::new(
                    OUTSIDE_ITS_CONTRACT,
                    format!("{} is asked nothing over {}", one.plugin, one.capability),
                    one.said(),
                    Remedy::new(format!("Prove {} again", one.plugin))
                        .with_detail(crate::plugin::prove_command(&one.plugin)),
                )
                .or_try(Remedy::new(format!(
                    "Where the proof fails, update {}",
                    one.plugin
                ))),
            ))
            .about(&one.plugin)
        })
        .collect()
}

/// The finding that comes to `verdict`.
fn found(verdict: Verdict) -> Finding {
    Finding::in_category(Category::Services, CHECK, TITLE, verdict)
}

#[cfg(test)]
mod tests;
