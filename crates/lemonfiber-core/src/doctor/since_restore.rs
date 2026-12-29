//! Whether what the last restores put back has been healthy since.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::restore::awaiting;
use crate::app::Ctx;
use crate::error::codes::restore::NOT_HEALTHY_SINCE;
use crate::error::{Problem, Remedy};
use crate::model::AwaitedRestore;

/// The name this check and anything answering it share.
const CHECK: &str = "services.since_restore";

/// The heading an operator reads this under.
const TITLE: &str = "What was restored has been healthy";

/// Looks for what a restore put back that has not been healthy since.
pub(crate) struct SinceRestoreCheck {
    /// The machine looked at.
    ctx: Ctx,
}

impl SinceRestoreCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    /// What looking came to.
    fn verdict(&self) -> Verdict {
        match awaiting::standing(&self.ctx) {
            Ok(awaited) if awaited.is_empty() => Verdict::Pass { note: None },
            Ok(awaited) => Verdict::Warn(waiting(&awaited)),
            Err(why) => Verdict::Unverified {
                reason: format!(
                    "which restored services have not been healthy yet could not be read: {}",
                    why.summary
                ),
                remedy: Remedy::new("Look at what each service does")
                    .with_detail("lemonfiber status"),
            },
        }
    }
}

/// The warning that `awaited` have not been healthy, each with the way back.
fn waiting(awaited: &[AwaitedRestore]) -> Problem {
    let said: Vec<String> = awaited.iter().map(AwaitedRestore::said).collect();
    Problem::declared(
        NOT_HEALTHY_SINCE,
        "Some services have not been healthy since they were restored",
    )
    .with_detail(said.join("\n"))
}

#[async_trait]
impl Check for SinceRestoreCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            self.verdict(),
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
