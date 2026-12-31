//! Whether the stack's proxy serves the routes lemonfiber gave it: not where somebody changed
//! its configuration, which lemonfiber leaves as they made it, so an address that ought to be
//! closed may answer still.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::bind::STILL_OPEN;
use crate::error::{Problem, Remedy};

/// The name this check's findings carry.
const CHECK: &str = "network.proxy-routes";

/// The heading the findings are read under.
const TITLE: &str = "Whether the stack's proxy serves lemonfiber's routes";

/// What a proxy's configuration somebody changed comes to.
pub(crate) struct Changed {
    /// What is said of it, with how to go on.
    pub(crate) said: String,
    /// Whether an address that ought to be closed may answer still.
    pub(crate) open: bool,
}

/// Reports a proxy whose configuration somebody changed.
pub(crate) struct ReroutingCheck {
    /// What it comes to, absent where nobody changed one.
    changed: Option<Changed>,
}

impl ReroutingCheck {
    /// A check over the configuration `changed` by somebody.
    #[must_use]
    pub(crate) const fn new(changed: Option<Changed>) -> Self {
        Self { changed }
    }

    /// What the check finds: a warning where an address that ought to be closed may be open,
    /// and otherwise that what the proxy serves is not known where somebody changed it.
    fn found(&self) -> Verdict {
        let Some(changed) = &self.changed else {
            return Verdict::Pass { note: None };
        };
        let remedy = Remedy::new("Once its files are set aside, have the routes written again")
            .with_detail("lemonfiber seed");
        if changed.open {
            return Verdict::Warn(Problem::new(
                STILL_OPEN,
                "an address that ought to be closed may answer still",
                changed.said.clone(),
                remedy,
            ));
        }
        Verdict::Unverified {
            reason: changed.said.clone(),
            remedy,
        }
    }
}

#[async_trait]
impl Check for ReroutingCheck {
    fn category(&self) -> Category {
        Category::Network
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Network,
            CHECK,
            TITLE,
            self.found(),
        )]
    }
}

#[cfg(test)]
mod tests;
