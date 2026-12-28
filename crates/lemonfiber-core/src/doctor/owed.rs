//! Whether a password a service was handed still opens another, because its replacement was
//! not made.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::cred::STILL_OPENS;
use crate::error::{Problem, Remedy};
use crate::settings::{Secrets, Shown};

/// The name this check and anything answering it share.
const CHECK: &str = "services.owed-password";

/// The heading an operator reads this under.
const TITLE: &str = "Passwords handed over and not replaced yet";

/// Names each secret handed to a service that is owed another in its place.
pub struct OwedCheck {
    /// Each such secret by its setting, with what it is owed.
    owed: Vec<(String, Shown)>,
}

impl OwedCheck {
    /// A check over what `secrets` holds.
    #[must_use]
    pub(crate) fn new(secrets: &Secrets) -> Self {
        Self {
            owed: secrets
                .owed()
                .map(|(name, owed)| (name.to_owned(), owed))
                .collect(),
        }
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
            verdict(&self.owed),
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
    let problem = Problem::new(
        STILL_OPENS,
        format!(
            "{} was handed to the request service and is not replaced yet",
            names.join(", ")
        ),
        "The request service was signed in with it, and a password it has seen is replaced \
         right after. That did not happen, so it still opens the media server.",
        Remedy::new("Seed again, which replaces it").with_detail("lemonfiber seed"),
    );
    Verdict::Warn(if refused {
        problem.or_try(
            Remedy::new(
                "Where the media server refused the password lemonfiber holds, set a new one in \
                 the media server itself, then record it",
            )
            .with_detail("lemonfiber config set <setting> <password>"),
        )
    } else {
        problem
    })
}

#[cfg(test)]
mod tests;
