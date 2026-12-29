//! Whether a service that belongs to whoever comes to it first is closed to the household,
//! or open to it while lemonfiber does not hold it.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::config::{NOT_OPENED, OWNERLESS};
use crate::error::{Problem, State};
use crate::model::{Ownerless, Unowned};

/// The name this check and anything answering it share.
const CHECK: &str = "config.unowned";

/// The family each service's finding is named under.
const FAMILY: &str = "config.unowned.";

/// The heading an operator reads this under.
const TITLE: &str = "Who becomes the owner of what the household reaches";

/// Names each service lemonfiber does not hold for certain, how it stands and what to do.
pub struct UnownedCheck {
    /// Each of them.
    unowned: Vec<Unowned>,
}

impl UnownedCheck {
    /// A check naming `unowned`.
    #[must_use]
    pub const fn new(unowned: Vec<Unowned>) -> Self {
        Self { unowned }
    }
}

#[async_trait]
impl Check for UnownedCheck {
    fn category(&self) -> Category {
        Category::Config
    }

    async fn run(&self) -> Vec<Finding> {
        if self.unowned.is_empty() {
            return vec![Finding::in_category(
                Category::Config,
                CHECK,
                TITLE,
                Verdict::Pass { note: None },
            )];
        }
        self.unowned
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
}

/// What an operator is told of `one`.
fn problem(one: &Unowned) -> Problem {
    let (code, meaning) = if one.standing == Ownerless::Closed {
        (
            NOT_OPENED,
            "It runs, and it is published to nobody at home until lemonfiber holds it. \
             Everything else runs on.",
        )
    } else {
        (
            OWNERLESS,
            "Everybody at home can reach it, and its owner can change everything in it.",
        )
    };
    Problem::new(code, one.why.clone(), meaning, one.remedy.clone()).in_state(State::Guided)
}

#[cfg(test)]
mod tests;
