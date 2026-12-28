//! Whether the settings name root as the user or the group the services run as, which setup
//! and a change of a setting refuse, so only a hand puts it there.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::Ctx;
use crate::config::{PGID_KEY, PUID_KEY};
use crate::error::codes::config::SERVICES_AS_ROOT;
use crate::error::Problem;

/// The name this check and anything answering it share.
const CHECK: &str = "config.service-user";

/// The heading an operator reads this under.
const TITLE: &str = "The services run as an ordinary user";

/// Reads whom the settings say the services run as.
pub(crate) struct RootUserCheck {
    /// Each setting that names root.
    named: Vec<&'static str>,
}

impl RootUserCheck {
    /// A check of the settings `ctx` keeps.
    #[must_use]
    pub(crate) fn of(ctx: &Ctx) -> Self {
        let file = ctx.settings.env_file.as_deref();
        let held = file.and_then(|file| crate::config::store::read(file).ok());
        let root = |key: &&str| {
            let given = held.as_ref().and_then(|held| held.get(key));
            given.and_then(|given| given.trim().parse::<u32>().ok()) == Some(0)
        };
        Self {
            named: [PUID_KEY, PGID_KEY].into_iter().filter(root).collect(),
        }
    }

    /// What reading them came to.
    fn verdict(&self) -> Verdict {
        if self.named.is_empty() {
            return Verdict::Pass { note: None };
        }
        let (_, instead) = crate::wizard::not_as_root();
        Verdict::Fail(
            Problem::declared(
                SERVICES_AS_ROOT,
                format!("Set to 0, which is root: {}", self.named.join(", ")),
            )
            .with_detail(instead),
        )
    }
}

#[async_trait]
impl Check for RootUserCheck {
    fn category(&self) -> Category {
        Category::Config
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Config,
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
