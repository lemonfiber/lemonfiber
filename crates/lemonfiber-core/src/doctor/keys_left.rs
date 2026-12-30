//! Whether keys lemonfiber filed at a media server the household left may still open it.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::cred::KEYS_LEFT;
use crate::error::{Problem, Remedy};

/// The name this check and anything answering it share.
const CHECK: &str = "services.keys-left";

/// The heading an operator reads this under.
const TITLE: &str = "Keys left at a media server the household left";

/// The keys that may be left at one media server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Keys {
    /// What the server is called.
    pub(crate) server: String,
    /// Each name keys are filed under there.
    pub(crate) names: Vec<String>,
}

/// Where the keys that may be left are read when the check runs.
pub(crate) trait Leaves: Send + Sync {
    /// Those at each such media server.
    fn left(&self) -> Vec<Keys>;
}

/// Names each media server keys may be left at, and what takes them away.
pub(crate) struct KeysLeftCheck {
    /// Where they are read.
    leaving: Arc<dyn Leaves>,
}

impl KeysLeftCheck {
    /// A check naming the keys `leaving` reads when it runs.
    #[must_use]
    pub(crate) fn new(leaving: Arc<dyn Leaves>) -> Self {
        Self { leaving }
    }
}

#[async_trait]
impl Check for KeysLeftCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            verdict(&self.leaving.left()),
        )]
    }
}

/// Pass where none may be left, and otherwise a warning naming each server and the names its
/// keys are filed under.
fn verdict(left: &[Keys]) -> Verdict {
    if left.is_empty() {
        return Verdict::Pass { note: None };
    }
    let each: Vec<String> = left
        .iter()
        .map(|one| format!("{} (filed as {})", one.server, one.names.join(" or ")))
        .collect();
    let servers: Vec<&str> = left.iter().map(|one| one.server.as_str()).collect();
    Verdict::Warn(
        Problem::new(
            KEYS_LEFT,
            format!("Keys may be left at {}", each.join(", ")),
            "The household watches on another media server now. A key filed there opens that \
             server whenever it runs.",
            Remedy::new("Start that server, then seed, which revokes them")
                .with_detail("lemonfiber seed"),
        )
        .or_try(Remedy::new(format!(
            "Or delete them in {} itself, under its API keys, then seed while it runs",
            servers.join(" and in ")
        ))),
    )
}

#[cfg(test)]
mod tests;
