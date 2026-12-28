//! Whether what an update that was cut off kept is still here after a restore of everything
//! moved it out of the way, and where.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::plugins::aside::left_aside;
use crate::app::Ctx;
use crate::error::codes::restore::SET_ASIDE_KEPT;
use crate::error::{Problem, Remedy};

/// The name this check and anything answering it share.
const CHECK: &str = "storage.set-aside";

/// The heading an operator reads this under.
const TITLE: &str = "What a restore moved out of the way";

/// Looks for each directory a restore of everything moved out of the way.
pub(crate) struct SetAsideCheck {
    /// The machine looked at.
    ctx: Ctx,
}

impl SetAsideCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    /// What looking came to.
    fn verdict(&self) -> Verdict {
        let left = match left_aside(&self.ctx) {
            Ok(left) if left.is_empty() => return Verdict::Pass { note: None },
            Ok(left) => left,
            Err(why) => {
                return Verdict::Unverified {
                    reason: format!(
                        "the directory of earlier plugin versions could not be read ({why}), so \
                         whether a restore left anything in it is not known"
                    ),
                    remedy: Remedy::new("Let lemonfiber read it, then check again"),
                }
            }
        };
        let named: Vec<&str> = left.iter().map(|one| one.plugin.as_str()).collect();
        let mut problem = Problem::declared(
            SET_ASIDE_KEPT,
            format!(
                "Moved out of the way by a restore, with its data and passwords: an earlier \
                 version of {}",
                named.join(", ")
            ),
        );
        for one in &left {
            problem = problem.or_try(Remedy::new(format!(
                "Delete {} once you need nothing of {} in it",
                one.at, one.plugin
            )));
        }
        Verdict::Warn(problem)
    }
}

#[async_trait]
impl Check for SetAsideCheck {
    fn category(&self) -> Category {
        Category::Storage
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Storage,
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
