//! Whether the plugin that holds the household's accounts can tell which of them have a password,
//! which a restore of them asks.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::staying::{holds_accounts, is_offered};
use crate::app::Ctx;
use crate::error::codes::restore::PASSWORDS_UNTOLD;
use crate::error::{Problem, Remedy};

/// The name this check and anything answering it share.
const CHECK: &str = "services.passwords-told";

/// The heading an operator reads this under.
const TITLE: &str = "Whether a restore can let the household back in";

/// Looks at what the plugin that holds the accounts offers.
pub(crate) struct UntriedCheck {
    /// The machine looked at.
    ctx: Ctx,
}

impl UntriedCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    /// What looking came to.
    fn verdict(&self) -> Verdict {
        let register = crate::app::plugins::read_or_empty(&self.ctx);
        let mut installed = register.installed().iter();
        let Some(holding) = installed.find(|one| holds_accounts(one)) else {
            return Verdict::Skipped {
                reason: "no plugin here holds the household's accounts".to_owned(),
            };
        };
        if is_offered(holding) {
            return Verdict::Pass { note: None };
        }
        let plugin = &holding.plugin;
        let mut problem = Problem::declared(
            PASSWORDS_UNTOLD,
            format!(
                "The {plugin} plugin cannot tell which accounts have a password, so a restore of \
                 them would switch everybody off"
            ),
        );
        problem.remedies = vec![Remedy::new(format!("Update {plugin}"))
            .with_detail(format!("lemonfiber plugin update {plugin}"))];
        Verdict::Warn(problem)
    }
}

#[async_trait]
impl Check for UntriedCheck {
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
