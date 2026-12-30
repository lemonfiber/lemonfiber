//! Whether a setting that keeps something from happening is recorded and cannot be read.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::error::codes::config::CONFIG_UNREADABLE;
use crate::error::{Problem, Remedy};
use crate::settings::own::{CROSS_SEED_EXCLUDED, MEMBER_HISTORY};

/// The name this check reports against.
const CHECK: &str = "services.unread-settings";

/// The heading an operator reads this under.
const TITLE: &str = "Settings that cannot be read";

/// Names each setting that keeps something from happening, is recorded and cannot be read,
/// with what is done meanwhile.
pub(crate) struct UnreadSettingsCheck {
    /// The machine whose settings are read.
    ctx: Ctx,
}

impl UnreadSettingsCheck {
    /// A check of the settings `ctx` reads.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for UnreadSettingsCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            verdict(&self.ctx),
        )]
    }
}

/// Pass where each reads, and a warning naming those that do not otherwise.
fn verdict(ctx: &Ctx) -> Verdict {
    let history = crate::settings::members_history(ctx).err().map(|why| {
        (
            MEMBER_HISTORY,
            format!("{why}. Members' viewing history counts as off, and nothing is kept under one"),
        )
    });
    let excluded = crate::settings::cross_seed_excluded(ctx).err().map(|why| {
        (
            CROSS_SEED_EXCLUDED,
            format!("{why}. No indexer is handed to the cross-seed tool until it can be read"),
        )
    });
    let unread: Vec<(&str, String)> = history.into_iter().chain(excluded).collect();
    if unread.is_empty() {
        return Verdict::Pass { note: None };
    }
    let (names, said): (Vec<&str>, Vec<String>) = unread.into_iter().unzip();
    Verdict::Warn(Problem::new(
        CONFIG_UNREADABLE,
        format!("{} cannot be read", names.join(" and ")),
        said.join(". "),
        Remedy::new("Set each one named again").with_detail("lemonfiber config set"),
    ))
}

#[cfg(test)]
mod tests;
