//! Whether a restore still owes a service its connections with the others, or a try of the
//! credentials it put back.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::restore::{household, owing};
use crate::app::Ctx;
use crate::error::codes::restore::NOT_RECONCILED;
use crate::error::codes::stack::SERVICE_SHUT;
use crate::error::{Problem, Remedy};
use crate::model::{OwedAfterRestore, WIRES_AGAIN};

/// The name this check and anything answering it share.
const CHECK: &str = "services.restored";

/// The heading an operator reads this under.
const TITLE: &str = "What the last restore put back";

/// Said where whoever left is not kept out of the restored accounts yet.
const STILL_IN: &str = "The media server stays stopped since the last restore: whoever left the \
                        household is not kept out of the restored accounts yet";

/// Looks for what the last restore still owes.
pub(crate) struct RestoredCheck {
    /// The machine looked at.
    ctx: Ctx,
}

impl RestoredCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    /// What looking came to.
    fn verdict(&self) -> Verdict {
        if household::stands(&self.ctx) {
            let problem = Problem::declared(SERVICE_SHUT, STILL_IN);
            return Verdict::Fail(match household::unkept_of(&self.ctx) {
                Some(why) => problem.with_detail(why),
                None => problem,
            });
        }
        if let Some(why) = owing::unread(&self.ctx) {
            return Verdict::Unverified {
                reason: format!(
                    "what the last restore still owes could not be read: {}",
                    why.summary
                ),
                remedy: Remedy::new(
                    "Wire the services again, then check their credentials with lemonfiber \
                     doctor --only credentials",
                )
                .with_detail(WIRES_AGAIN),
            };
        }
        let owed = owing::standing(&self.ctx);
        if owed.is_empty() {
            return Verdict::Pass { note: None };
        }
        Verdict::Warn(owing_still(&owed))
    }
}

/// The warning that `owed` is still to be done, with what does it.
fn owing_still(owed: &[OwedAfterRestore]) -> Problem {
    let said: Vec<String> = owed.iter().map(OwedAfterRestore::said).collect();
    let problem = Problem::declared(
        NOT_RECONCILED,
        "The last restore is not reconciled yet: some services were not connected to each other \
         again, or their credentials were not checked",
    )
    .with_detail(said.join("\n"));
    if owed.iter().any(|one| one.wiring) {
        problem.or_try(
            Remedy::new("Or, where they run already, connect them again").with_detail(WIRES_AGAIN),
        )
    } else {
        problem
    }
}

#[async_trait]
impl Check for RestoredCheck {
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
