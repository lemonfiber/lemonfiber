//! Whether the media server still takes the administrator's password lemonfiber holds.
//!
//! Its adapter signs in with that password for everything it does, so without one that
//! works nothing of lemonfiber's works at the media server, while the server itself plays
//! on. Where the server took neither the password in force nor the one waiting to replace
//! it, that is read from the record and not asked again: a server that counts wrong
//! passwords locks the account over the asking.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_contract::capabilities::identity::source;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::cred::ADMINISTRATOR_REFUSED;
use crate::error::{Problem, Remedy};
use crate::ports::service::Failure;

/// The media server's administrator, as lemonfiber holds the password of it.
pub(crate) struct Administrator {
    /// The id of the media server, which names the finding.
    pub(crate) id: String,
    /// What the media server is called.
    pub(crate) name: String,
    /// The setting its administrator's password is recorded under.
    pub(crate) setting: String,
    /// Whether it took neither the password in force nor the one waiting to replace it.
    pub(crate) refused: bool,
    /// The adapter it is asked through, or nothing where it cannot be asked.
    pub(crate) asked: Option<Arc<dyn source::Fills>>,
}

/// Reports whether the media server takes the administrator's password lemonfiber holds.
pub(crate) struct AdministratorCheck {
    /// The administrator, or nothing where lemonfiber holds no password for one.
    administrator: Option<Administrator>,
}

impl AdministratorCheck {
    /// A check over `administrator`.
    #[must_use]
    pub(crate) const fn new(administrator: Option<Administrator>) -> Self {
        Self { administrator }
    }
}

#[async_trait]
impl Check for AdministratorCheck {
    fn category(&self) -> Category {
        Category::Credentials
    }

    async fn run(&self) -> Vec<Finding> {
        let Some(administrator) = &self.administrator else {
            return Vec::new();
        };
        vec![Finding::in_category(
            Category::Credentials,
            &format!("credentials.{}", administrator.id),
            &format!("{} administrator's password", administrator.name),
            verdict(administrator).await,
        )
        .about(&administrator.id)]
    }
}

/// What the password comes to at the media server.
async fn verdict(administrator: &Administrator) -> Verdict {
    if administrator.refused {
        return Verdict::Fail(refused(administrator));
    }
    let Some(asked) = &administrator.asked else {
        return Verdict::Skipped {
            reason: format!(
                "{} could not be asked yet; the adapter in front of it is still starting or \
                 has not answered as its contract says, and a later run proves it once it does",
                administrator.name
            ),
        };
    };
    match asked.household().await {
        Ok(_) => Verdict::Pass { note: None },
        Err(Failure::Unauthorised { .. }) => Verdict::Fail(refused(administrator)),
        Err(_) => Verdict::Unverified {
            reason: format!(
                "{} did not answer with who is in the household, so its administrator's \
                 password could not be proven",
                administrator.name
            ),
            remedy: Remedy::new("Check the service is running, then check again")
                .with_detail("lemonfiber ps"),
        },
    }
}

/// The media server refuses every password lemonfiber holds for its administrator, and
/// what gives lemonfiber one that works.
fn refused(administrator: &Administrator) -> Problem {
    let Administrator { name, setting, .. } = administrator;
    let account = crate::config::MEDIA_SERVER_ADMIN_USER;
    Problem::new(
        ADMINISTRATOR_REFUSED,
        format!("{name} refuses the administrator's password lemonfiber holds"),
        format!(
            "lemonfiber signs in to {name} as {account}, and {name} does not take the password \
             it holds. Until it holds one that works it cannot invite anybody, show the \
             household or connect the request service there. {name} itself keeps running: \
             whoever has an account signs in and watches as before."
        ),
        Remedy::new(format!(
            "Set a new password for {account} in {name} itself, record it here, and let \
             lemonfiber hand it on"
        ))
        .with_detail(format!(
            "lemonfiber config set {setting} <password>, then lemonfiber seed"
        )),
    )
}

#[cfg(test)]
mod tests;
