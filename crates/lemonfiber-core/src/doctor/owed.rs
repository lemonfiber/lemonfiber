//! Whether a password a service was handed still opens another, because its replacement was
//! not made.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::cred::STILL_OPENS;
use crate::error::{Problem, Remedy};
use crate::settings::Shown;

/// The name this check and anything answering it share.
const CHECK: &str = "services.owed-password";

/// The heading an operator reads this under.
const TITLE: &str = "Passwords handed over and not replaced yet";

/// Where the secrets owed another in their place are read when the check runs.
pub(crate) trait Owes: Send + Sync {
    /// Each such secret by its setting, with what it is owed.
    fn owed(&self) -> Vec<(String, Shown)>;
}

/// Names each secret handed to a service that is owed another in its place.
pub struct OwedCheck {
    /// Where they are read.
    owing: Arc<dyn Owes>,
}

impl OwedCheck {
    /// A check naming the secrets `owing` is owed when it runs.
    #[must_use]
    pub(crate) fn new(owing: Arc<dyn Owes>) -> Self {
        Self { owing }
    }
}

#[async_trait]
impl Check for OwedCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            verdict(&self.owing.owed()),
        )]
    }
}

/// Pass where none is owed, and otherwise a warning naming each, with what makes the
/// replacement: the next seed, or the operator where the server refused it.
fn verdict(owed: &[(String, Shown)]) -> Verdict {
    if owed.is_empty() {
        return Verdict::Pass { note: None };
    }
    let names: Vec<&str> = owed.iter().map(|(name, _)| name.as_str()).collect();
    let refused = owed.iter().any(|(_, owed)| *owed == Shown::Refused);
    let waiting = owed.iter().any(|(_, owed)| *owed == Shown::Owed);
    let seeding = Remedy::new("Seed again, which replaces it").with_detail("lemonfiber seed");
    let setting = Remedy::new(
        "Where the media server refused the password lemonfiber holds, set a new one in the \
         media server itself, then record it",
    )
    .with_detail("lemonfiber config set <setting> <password>");
    let problem = Problem::new(
        STILL_OPENS,
        format!(
            "{} was handed to the request service and is not replaced yet",
            names.join(", ")
        ),
        "The request service was signed in with it, and a password it has seen is replaced \
         right after. That did not happen, so it still opens the media server.",
        if waiting { seeding } else { setting.clone() },
    );
    Verdict::Warn(if waiting && refused {
        problem.or_try(setting)
    } else {
        problem
    })
}

#[cfg(test)]
mod tests;
