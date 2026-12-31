//! Whether every service told where it answers was told the name this machine has now.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::project::Misnamed;
use crate::error::codes::setting::OLD_NAME;
use crate::error::{Problem, Remedy, State};

/// The name this check's findings carry.
const CHECK: &str = "services.machine-name";

/// The heading the findings are read under.
const TITLE: &str = "The name services know this machine by";

/// Names each service that refuses the name this machine has now.
pub(crate) struct RenamedCheck {
    /// Those services.
    misnamed: Vec<Misnamed>,
}

impl RenamedCheck {
    /// A check naming each of `misnamed`.
    pub(crate) const fn new(misnamed: Vec<Misnamed>) -> Self {
        Self { misnamed }
    }

    /// Pass where none refuses it, and a warning naming each that does.
    fn verdict(&self) -> Verdict {
        if self.misnamed.is_empty() {
            return Verdict::Pass { note: None };
        }
        let said: Vec<String> = self
            .misnamed
            .iter()
            .map(|one| format!("{} at {}", one.service, one.refused))
            .collect();
        Verdict::Warn(
            Problem::new(
                OLD_NAME,
                "This machine has a new name some services were not told",
                format!(
                    "A link there is refused until they are told it: {}. Starting the stack \
                     tells them.",
                    said.join(", ")
                ),
                Remedy::new("Start the stack once").with_detail("lemonfiber up"),
            )
            .in_state(State::Guided),
        )
    }
}

#[async_trait]
impl Check for RenamedCheck {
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
}

#[cfg(test)]
mod tests;
