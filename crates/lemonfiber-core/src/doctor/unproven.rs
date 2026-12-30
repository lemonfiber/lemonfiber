//! Whether a service is held back, or left running, because a proof owed it did not hold.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::Ctx;
use crate::error::codes::stack::SERVICE_OWED;
use crate::error::{Problem, Remedy};
use crate::plugin::{marks, Mark, Stands};

/// The name this check and anything answering it share.
const CHECK: &str = "services.owed-proofs";

/// The heading an operator reads this under.
const TITLE: &str = "Services a proof did not hold for";

/// Looks for the marks such a proof leaves.
pub(crate) struct UnprovenCheck {
    /// The machine looked at.
    ctx: Ctx,
}

impl UnprovenCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    /// What looking came to.
    fn verdict(&self) -> Verdict {
        let register = match crate::app::plugins::read(&self.ctx) {
            Ok(register) => register,
            Err(why) => {
                return Verdict::Unverified {
                    reason: format!("what is installed could not be read: {}", why.summary),
                    remedy: Remedy::new("Make that record readable, then run the doctor again"),
                }
            }
        };
        let marked = marks(register.installed());
        if marked.is_empty() {
            return Verdict::Pass { note: None };
        }
        Verdict::Fail(unproven(&marked))
    }
}

/// The problem that a proof did not hold for each of `marked`, with what asks it again.
fn unproven(marked: &[Mark]) -> Problem {
    let said = marked.iter().map(|mark| match mark.stands {
        Stands::Running { .. } => format!("{} runs, and could not be stopped", mark.service),
        Stands::Stopped => format!("{} is held back", mark.service),
    });
    let said: Vec<String> = said.collect();
    let plugins = marked.iter().filter_map(|mark| mark.plugin.as_deref());
    let plugins: std::collections::BTreeSet<&str> = plugins.collect();
    let mut problem = Problem::declared(
        SERVICE_OWED,
        format!(
            "A proof its plugin owes was asked and did not hold: {}",
            said.join("; ")
        ),
    );
    problem.remedies = plugins
        .into_iter()
        .map(|plugin| {
            Remedy::new(format!("Ask what {plugin} owes again"))
                .with_detail(format!("lemonfiber plugin prove {plugin}"))
        })
        .collect();
    problem
}

#[async_trait]
impl Check for UnprovenCheck {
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
