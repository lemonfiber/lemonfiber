//! Whether a credential of the operator's waits for a grant before a third-party plugin's
//! service filling what the core hands it to is handed it.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::credential::Granted;
use crate::error::codes::plugin::GRANT_WAITING;
use crate::error::{Problem, Remedy, State};

/// The name this check and anything answering it share.
const CHECK: &str = "credentials.withheld";

/// The heading an operator reads this under.
const TITLE: &str = "Your credentials a third-party plugin is not handed";

/// Where the operator's credentials waiting for a grant are read when the check runs.
#[async_trait]
pub trait Grants: Send + Sync {
    /// Each credential of the operator's a third-party plugin's service waits to be granted,
    /// and none where none waits.
    ///
    /// # Errors
    ///
    /// `()` where what is installed cannot be read.
    async fn withheld(&self) -> Result<Vec<Granted>, ()>;
}

/// Names each credential of the operator's withheld from a third-party plugin's service,
/// why, and the grant that hands it over.
pub struct WithheldCheck {
    /// Where the credentials waiting for a grant are read.
    grants: Arc<dyn Grants>,
}

impl WithheldCheck {
    /// A check naming the credentials `grants` holds waiting when it runs.
    #[must_use]
    pub fn new(grants: Arc<dyn Grants>) -> Self {
        Self { grants }
    }
}

#[async_trait]
impl Check for WithheldCheck {
    fn category(&self) -> Category {
        Category::Credentials
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Credentials,
            CHECK,
            TITLE,
            verdict(self.grants.withheld().await),
        )]
    }
}

/// Pass where nothing waits, a warning naming each credential, the plugin, its service and
/// the grant otherwise, and unverified where what is installed cannot be read.
fn verdict(withheld: Result<Vec<Granted>, ()>) -> Verdict {
    let Ok(withheld) = withheld else {
        return Verdict::Unverified {
            reason: "the record of what is installed could not be read, so whether a plugin \
                     waits for one of your credentials is not known"
                .to_owned(),
            remedy: Remedy::new("Read what is installed, which says why the record cannot be read")
                .with_detail("lemonfiber plugin installed"),
        };
    };
    if withheld.is_empty() {
        return Verdict::Pass { note: None };
    }
    let credentials: Vec<String> = withheld
        .iter()
        .map(|one| crate::text::plain(&one.credential))
        .collect();
    let said: Vec<String> = withheld.iter().map(said).collect();
    let cures: Vec<String> = withheld
        .iter()
        .map(|one| crate::plugin::grant_command(&one.plugin, &one.credential))
        .collect();
    let many = withheld.len() > 1;
    Verdict::Warn(
        Problem::new(
            GRANT_WAITING,
            format!(
                "{} {} not handed to a third-party plugin until you approve it",
                credentials.join(", "),
                if many { "are" } else { "is" }
            ),
            format!(
                "{}. A third-party plugin keeps what it is handed, so lemonfiber hands it your \
                 own credentials only on your grant.",
                said.join(". ")
            ),
            Remedy::new("Grant each one where you trust the plugin with it")
                .with_detail(cures.join("; ")),
        )
        .in_state(State::Guided),
    )
}

/// One credential withheld, in a sentence: the plugin, its service and what it fills.
fn said(one: &Granted) -> String {
    let service = one.asks.as_deref().unwrap_or(&one.plugin);
    format!(
        "The {} plugin's {} fills {} and is not handed {}",
        crate::text::plain(&one.plugin),
        crate::text::plain(service),
        crate::text::plain(&one.serves),
        crate::text::plain(&one.credential)
    )
}

#[cfg(test)]
mod tests;
