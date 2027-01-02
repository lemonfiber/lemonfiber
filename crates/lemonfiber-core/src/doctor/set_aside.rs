//! Whether what an update that was cut off kept or stored is still here after it was moved out
//! of the way, and where, and which files of a service were put aside for others.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::Ctx;
use crate::app::plugins::aside::{SetAside, left_aside};
use crate::app::project::sparing::{Aside, put_aside};
use crate::error::codes::restore::SET_ASIDE_KEPT;
use crate::error::{Problem, Remedy};

/// The name this check and anything answering it share.
const CHECK: &str = "storage.set-aside";

/// The heading an operator reads this under.
const TITLE: &str = "What was moved out of the way";

/// Looks for each directory moved out of the way of every later act.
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
        let left = left_aside(&self.ctx).map_err(|why| {
            format!(
                "the directory of earlier plugin versions could not be read ({why}), so whether \
                 anything was left in it is not known"
            )
        });
        let found = left.and_then(|left| {
            let put = put_aside(&self.ctx).map_err(|why| {
                format!("whether files of a service were put aside is not known: {why}")
            })?;
            Ok((left, put))
        });
        match found {
            Ok((left, put)) if left.is_empty() && put.is_empty() => Verdict::Pass { note: None },
            Ok((left, put)) => Verdict::Warn(problem(&left, &put)),
            Err(reason) => Verdict::Unverified {
                reason,
                remedy: Remedy::new("Let lemonfiber read it, then check again"),
            },
        }
    }
}

/// What is said of `left`, what was kept of an update that was cut off, and `put`, the files of
/// services others took the place of.
fn problem(left: &[SetAside], put: &[Aside]) -> Problem {
    let mut said = Vec::new();
    if !left.is_empty() {
        let named: Vec<&str> = left.iter().map(|one| one.plugin.as_str()).collect();
        said.push(format!(
            "Moved out of the way, with its data and passwords, since an update was cut off: {}",
            named.join(", ")
        ));
    }
    if !put.is_empty() {
        let mut named: Vec<&str> = put.iter().map(|one| one.service.as_str()).collect();
        named.dedup();
        said.push(format!(
            "Files put aside since others were put in their place: {}",
            named.join(", ")
        ));
    }
    let mut problem = Problem::declared(SET_ASIDE_KEPT, said.join(". "));
    for one in left {
        problem = problem.or_try(Remedy::new(format!(
            "Delete {} once you need nothing of {} in it",
            one.at, one.plugin
        )));
    }
    for one in put {
        problem = problem.or_try(Remedy::new(format!(
            "Delete {} once nothing is missing in {}",
            one.at.display(),
            one.service
        )));
    }
    problem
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
