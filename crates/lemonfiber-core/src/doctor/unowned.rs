//! Whether lemonfiber holds each service that belongs to whoever comes to it first, and how one
//! it does not hold stands.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::config::{NOT_OPENED, OWNERLESS, PART_UNCLAIMED};
use crate::error::{Problem, State};
use crate::model::{Ownerless, Unowned};

/// The name this check and anything answering it share.
const CHECK: &str = "config.unowned";

/// The family each service's finding is named under.
const FAMILY: &str = "config.unowned.";

/// The heading an operator reads this under.
const TITLE: &str = "Who becomes the owner of what belongs to whoever comes first";

/// Where the services lemonfiber does not hold for certain are read when the check runs.
#[async_trait]
pub trait Stands: Send + Sync {
    /// Each of them, with how it stands.
    async fn unowned(&self) -> Vec<Unowned>;
}

/// Names each service lemonfiber does not hold for certain, how it stands and what to do.
pub struct UnownedCheck {
    /// Where they are read.
    standing: Arc<dyn Stands>,
}

impl UnownedCheck {
    /// A check naming the services `standing` reads when it runs.
    #[must_use]
    pub fn new(standing: Arc<dyn Stands>) -> Self {
        Self { standing }
    }
}

#[async_trait]
impl Check for UnownedCheck {
    fn category(&self) -> Category {
        Category::Config
    }

    async fn run(&self) -> Vec<Finding> {
        findings(&self.standing.unowned().await)
    }
}

/// A warning for each of `unowned`, and one pass where there is none.
fn findings(unowned: &[Unowned]) -> Vec<Finding> {
    if unowned.is_empty() {
        return vec![Finding::in_category(
            Category::Config,
            CHECK,
            TITLE,
            Verdict::Pass { note: None },
        )];
    }
    unowned
        .iter()
        .map(|one| {
            Finding::in_category(
                Category::Config,
                &format!("{FAMILY}{}", one.service),
                TITLE,
                Verdict::Warn(problem(one)),
            )
        })
        .collect()
}

/// What an operator is told of `one`.
fn problem(one: &Unowned) -> Problem {
    let (code, meaning) = match one.standing {
        Ownerless::Closed | Ownerless::Unrecorded => (
            NOT_OPENED,
            "It runs, and it is published to nobody at home until lemonfiber holds it. \
             Everything else runs on.",
        ),
        Ownerless::Elsewhere | Ownerless::SignedOut => (
            PART_UNCLAIMED,
            "What lemonfiber does there as its administrator does not happen until lemonfiber \
             holds it again. Everything else runs on.",
        ),
        Ownerless::Reachable
        | Ownerless::Lost
        | Ownerless::Refused
        | Ownerless::Silent
        | Ownerless::Nobodys
        | Ownerless::Unguarded => (
            OWNERLESS,
            "Its owner can change everything in it, and whoever reaches it can become that.",
        ),
    };
    Problem::new(code, one.why.clone(), meaning, one.remedy.clone()).in_state(State::Guided)
}

#[cfg(test)]
mod tests;
