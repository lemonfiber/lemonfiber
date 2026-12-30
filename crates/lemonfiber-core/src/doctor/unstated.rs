//! Whether each plugin states what it offers of the contracts it speaks, and what updates one
//! that does not.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::error::codes::plugin::STATES_NOTHING;
use crate::error::{Problem, Remedy};
use crate::plugin::{update_command, Unstated};

/// The name this check and anything answering it share.
const CHECK: &str = "services.unstated";

/// The heading an operator reads this under.
const TITLE: &str = "Plugins that do not say what they offer";

/// Names each plugin installed here that does not state what it offers.
pub(crate) struct UnstatedCheck {
    /// The machine whose record is read.
    ctx: Ctx,
}

impl UnstatedCheck {
    /// A check of what is installed on the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for UnstatedCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        match crate::app::plugins::read(&self.ctx) {
            Ok(register) => findings(&Unstated::among(register.installed())),
            Err(unread) => vec![found(Verdict::Fail(*unread))],
        }
    }
}

/// One finding for each of `silent`, and a passing one where none is.
fn findings(silent: &[Unstated]) -> Vec<Finding> {
    if silent.is_empty() {
        return vec![found(Verdict::Pass { note: None })];
    }
    silent
        .iter()
        .map(|one| {
            found(Verdict::Warn(Problem::new(
                STATES_NOTHING,
                format!("{} does not say what it offers", one.plugin),
                one.said(),
                Remedy::new(format!("Update {}", one.plugin))
                    .with_detail(update_command(&one.plugin)),
            )))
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
