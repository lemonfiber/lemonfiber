//! Whether every address the operator names for a service to answer at is one it can be told.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::setting::NO_ADDRESS;
use crate::error::{Problem, Remedy, State};

/// The name this check's findings carry.
pub(crate) const CHECK: &str = "services.addresses";

/// The heading the findings are read under.
const TITLE: &str = "The addresses services answer at";

/// Each setting recorded with an entry that is no address, with those entries.
pub(crate) struct AddressesCheck {
    /// The settings and their entries.
    unread: Vec<(String, Vec<String>)>,
}

impl AddressesCheck {
    /// A check naming each of `unread`.
    pub(crate) const fn new(unread: Vec<(String, Vec<String>)>) -> Self {
        Self { unread }
    }

    /// Pass where every entry is an address, and a warning naming each that is not.
    fn verdict(&self) -> Verdict {
        if self.unread.is_empty() {
            return Verdict::Pass { note: None };
        }
        let said: Vec<String> = self
            .unread
            .iter()
            .map(|(setting, entries)| format!("{setting} names {}", entries.join(", ")))
            .collect();
        Verdict::Warn(
            Problem::new(
                NO_ADDRESS,
                "A setting names an address that is not one",
                format!(
                    "{}. Each is left out, so a page opened there does not fill in; every other \
                     address keeps working.",
                    said.join(". ")
                ),
                Remedy::new(
                    "Give each address as a host name or an IP address, with or without a port",
                )
                .with_detail("lemonfiber settings set <setting>=<address>,<address>"),
            )
            .in_state(State::Guided),
        )
    }
}

#[async_trait]
impl Check for AddressesCheck {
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
