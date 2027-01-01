//! Whether alerts wait for a run that sends them: a console delivers what is owed, and what
//! a service told while none ran is kept until one does.

use std::path::PathBuf;

use async_trait::async_trait;
use lunarlight_problem::plural::s;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::error::Problem;
use crate::error::codes::notify::ALERTS_WAITING;
use crate::notify::fanning::{LATE, untried};

/// The name this check and anything answering it share.
const CHECK: &str = "services.alerts-waiting";

/// The heading an operator reads this under.
const TITLE: &str = "Alerts waiting to be sent";

/// Reads what is owed each notification back-end.
pub(crate) struct UndeliveredCheck {
    /// Where the back-ends are kept, where anywhere is.
    kept: Option<PathBuf>,
    /// Now, in seconds since the Unix epoch.
    now: u64,
}

impl UndeliveredCheck {
    /// A check of the back-ends `kept` holds, as of `now`.
    #[must_use]
    pub(crate) const fn new(kept: Option<PathBuf>, now: u64) -> Self {
        Self { kept, now }
    }

    /// What reading them came to.
    fn verdict(&self) -> Verdict {
        let waiting = match self
            .kept
            .as_deref()
            .map(|path| untried(path, self.now.saturating_sub(LATE)))
        {
            None | Some(Ok(0)) => return Verdict::Pass { note: None },
            Some(Ok(waiting)) => waiting,
            Some(Err(why)) => {
                return Verdict::Unverified {
                    reason: format!("whether an alert waits to be sent is not known: {why}"),
                    remedy: crate::error::Remedy::new("Look at what keeps it from being read")
                        .with_detail("lemonfiber notify list"),
                };
            }
        };
        Verdict::Warn(Problem::declared(
            ALERTS_WAITING,
            format!(
                "Waiting to be sent because the web interface has not run since: {waiting} alert{}",
                s(waiting)
            ),
        ))
    }
}

#[async_trait]
impl Check for UndeliveredCheck {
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
