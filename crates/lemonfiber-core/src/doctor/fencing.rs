//! Whether the engine's containers can hold the rules the services running behind a fence
//! run behind, asked of the fence's image where this machine has it.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::error::codes::stack::FENCE_UNHELD;
use crate::error::{Problem, Remedy};
use crate::fence::asking::{pinned, Engine, Unshown};
use crate::ports::program::Program;

/// The name this check and anything answering it share.
const CHECK: &str = "services.fence";

/// The heading an operator reads this under.
const TITLE: &str = "Services running behind a fence";

/// Asks the engine whether its containers hold a fence's rules.
pub(crate) struct FenceCheck {
    /// Runs the fence's image once.
    program: Arc<dyn Program>,
    /// The fence's image this build pins, where it pins one.
    image: Option<&'static str>,
    /// Each service running behind a fence.
    fenced: Vec<String>,
}

impl FenceCheck {
    /// A check over the services `fenced`, running `image` through `program`.
    #[must_use]
    pub(crate) fn new(
        program: Arc<dyn Program>,
        image: Option<&'static str>,
        mut fenced: Vec<String>,
    ) -> Self {
        fenced.sort_unstable();
        Self {
            program,
            image,
            fenced,
        }
    }

    /// What asking the engine came to.
    async fn verdict(&self) -> Verdict {
        if self.fenced.is_empty() {
            return Verdict::Skipped {
                reason: "no service runs behind a fence".to_owned(),
            };
        }
        let engine = Engine {
            program: self.program.as_ref(),
            fetching: None,
        };
        match pinned(engine, self.image).await {
            Ok(()) => Verdict::Pass {
                note: Some(format!(
                    "this engine's containers hold the rules these services run behind: {}",
                    self.fenced.join(", ")
                )),
            },
            Err(Unshown::Cannot(why)) => Verdict::Fail(
                Problem::new(
                    FENCE_UNHELD,
                    format!(
                        "This engine's containers cannot hold the firewall rules these \
                         services run behind: {}",
                        self.fenced.join(", ")
                    ),
                    "A start leaves each of them out while that is so, and one that would \
                     leave out a service already running here is refused before it changes \
                     anything.",
                    Remedy::new("Move the stack to an engine on a system with nftables"),
                )
                .with_detail(why),
            ),
            Err(Unshown::Unasked(why)) => unconfirmed(&why),
        }
    }
}

/// The verdict where the engine was not asked, or answered nothing that can be read.
fn unconfirmed(why: &str) -> Verdict {
    Verdict::Unverified {
        reason: format!(
            "whether this engine's containers can hold a fence's rules is not known: {why}"
        ),
        remedy: Remedy::new(
            "Start a form that runs one of these services, which fetches the fence's image, \
             then check again",
        ),
    }
}

#[async_trait]
impl Check for FenceCheck {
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
