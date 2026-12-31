//! Which settings written in the environment file are not in force, since they are read from the
//! settings store.

use async_trait::async_trait;

use crate::app::Ctx;
use crate::doctor::{Category, Check, Finding, Reported, Verdict};
use crate::error::codes::setting::PASSED_OVER;
use crate::error::{Problem, Remedy};
use crate::origin::Origin;
use crate::settings::passed_over::{passed_over, PassedOver};

/// The name this check reports against, and what the finding of each line begins with.
const CHECK: &str = "config.passed-over";

/// The heading an operator reads this under.
const TITLE: &str = "Settings in the settings file";

/// Names each line that is not in force.
pub(super) struct PassedOverCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl PassedOverCheck {
    /// A check of the environment file `ctx` reads.
    #[must_use]
    pub(super) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for PassedOverCheck {
    fn category(&self) -> Category {
        Category::Config
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: Origin::Bundled,
        })
    }

    async fn run(&self) -> Vec<Finding> {
        found(&self.ctx)
    }
}

/// The finding on each line of `ctx`'s environment file that is not in force, or that there is
/// none.
fn found(ctx: &Ctx) -> Vec<Finding> {
    let lines = passed_over(ctx);
    if lines.is_empty() {
        let verdict = Verdict::Pass {
            note: Some("every setting in the settings file is in force".to_owned()),
        };
        return vec![Finding::in_category(
            Category::Config,
            CHECK,
            TITLE,
            verdict,
        )];
    }
    lines
        .iter()
        .map(|one| {
            let check = format!("config.passed-over.{}", one.key);
            let verdict = Verdict::Warn(told(one));
            Finding::in_category(Category::Config, &check, TITLE, verdict)
        })
        .collect()
}

/// What the operator is told of the line `one`.
fn told(one: &PassedOver) -> Problem {
    Problem::new(
        PASSED_OVER,
        one.said(),
        "What the line says changes nothing until it is set with lemonfiber.",
        Remedy::new("To use what the line says, set it to that value").with_detail(one.setting()),
    )
    .or_try(Remedy::new(
        "To leave the setting as it is, delete the line from the settings file",
    ))
}

#[cfg(test)]
mod tests;
