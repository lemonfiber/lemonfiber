//! Whether the media server still takes the administrator's password lemonfiber holds.
//!
//! Its adapter signs in with that password for everything it does, so without one that
//! works nothing of lemonfiber's works at the media server, while the server itself plays
//! on. Where the server took neither the password in force nor the one waiting to replace
//! it, that is read from the record and not asked again: a server that counts wrong
//! passwords locks the account over the asking.
//!
//! A refusal is kept with the password it is about, until another is recorded or the server
//! takes it. A surface that asks by itself is answered from that; somebody asking has the
//! server asked again.
//!
//! Where the password held replaced another, a repair sets the one held on the server again,
//! opening it once with the one before, which opens nothing there afterwards.
//!
//! A password on record as refused is asked about itself, since the adapter answers for
//! whichever one it was handed. So is one whose request was just refused, since a media
//! server refuses a request whose session another sign-in ended as it refuses a password.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_contract::capabilities::identity::source;

use super::{Category, Check, Finding, Mend, Verdict};
use crate::app::Ctx;
use crate::app::targets::{MediaServer, last_refused, recorded_secret};
use crate::error::codes::cred::ADMINISTRATOR_REFUSED;
use crate::error::{Problem, Remedy, State};
use crate::ports::service::{Failure, NOT_ASKED_AGAIN};
use crate::repair::{ASK_FOR_REPAIRS, Attempt, Repair};

/// The media server's administrator, as lemonfiber holds the password of it.
pub(crate) struct Administrator {
    /// The id of the media server, which names the finding.
    pub(crate) id: String,
    /// What the media server is called.
    pub(crate) name: String,
    /// The setting its administrator's password is recorded under.
    pub(crate) setting: String,
    /// What is on record of the password held, so that it is not asked about.
    pub(crate) on_record: OnRecord,
    /// The adapter it is asked through, or nothing where it cannot be asked.
    pub(crate) asked: Option<Arc<dyn source::Fills>>,
    /// The machine it is recorded on.
    pub(crate) ctx: Ctx,
    /// The server the password held is set on again, or nothing where none before it is kept.
    pub(crate) earlier: Option<MediaServer>,
}

/// What is on record of whether the media server takes the password held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnRecord {
    /// Nothing that keeps it from being asked.
    Nothing,
    /// It took neither the password in force nor the one waiting to replace it.
    Neither,
    /// It refused the password in force when it was last asked, and nobody asks now.
    Refused,
}

impl Administrator {
    /// The name its finding carries.
    fn reported_as(&self) -> String {
        format!("credentials.{}", self.id)
    }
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
        found(self.administrator.as_ref()).await
    }

    fn mender(&self) -> Option<&dyn Mend> {
        Some(self)
    }
}

/// The one finding over `administrator`, or none where lemonfiber holds no password for one.
async fn found(administrator: Option<&Administrator>) -> Vec<Finding> {
    let Some(administrator) = administrator else {
        return Vec::new();
    };
    vec![
        Finding::in_category(
            Category::Credentials,
            &administrator.reported_as(),
            &format!("{} administrator's password", administrator.name),
            verdict(administrator).await,
        )
        .about(&administrator.id),
    ]
}

#[async_trait]
impl Mend for AdministratorCheck {
    fn repairs(&self, found: &[Finding]) -> Vec<Repair> {
        self.administrator
            .iter()
            .filter(|one| one.earlier.is_some())
            .filter(|one| {
                found.iter().any(|finding| {
                    finding.check == one.reported_as()
                        && matches!(finding.verdict, Verdict::Fail(_))
                })
            })
            .map(|one| Repair {
                check: one.reported_as(),
                does: format!(
                    "Set the administrator's password lemonfiber holds on {} again, signing in \
                     once with the one it held before, which stops working there",
                    one.name
                ),
                effects: vec![format!(
                    "Whoever is signed in to {} as {} is signed out",
                    one.name,
                    crate::config::MEDIA_SERVER_ADMIN_USER
                )],
                reversible: false,
            })
            .collect()
    }

    fn writes_to(&self, _repair: &Repair) -> Vec<String> {
        self.administrator
            .iter()
            .map(|one| one.setting.clone())
            .collect()
    }

    async fn mend(&self, _repair: &Repair) -> Attempt {
        mended(self).await
    }
}

/// The password held set on the media server again, and what it came to.
async fn mended(check: &AdministratorCheck) -> Attempt {
    let earlier = check
        .administrator
        .as_ref()
        .and_then(|one| Some((&one.ctx, one.earlier.as_ref()?)));
    let Some((ctx, server)) = earlier else {
        return Attempt::Stopped {
            leaving: "no earlier password is kept, so nothing was changed".to_owned(),
        };
    };
    match crate::app::credentials::pending::returned(ctx, server).await {
        Ok(()) => Attempt::carried(),
        Err(leaving) => Attempt::Stopped { leaving },
    }
}

/// What the password comes to at the media server.
async fn verdict(administrator: &Administrator) -> Verdict {
    if administrator.on_record != OnRecord::Nothing {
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
    if last_refused(&administrator.ctx, &administrator.setting) {
        return confirmed(administrator, asked.as_ref()).await;
    }
    match asked.household().await {
        Err(Failure::Unauthorised { .. }) => confirmed(administrator, asked.as_ref()).await,
        answered => answers(administrator, &answered),
    }
}

/// How long the sign-ins that may have ended the adapter's session are given to finish before
/// the adapter is asked again.
const SETTLING: std::time::Duration = std::time::Duration::from_secs(1);

/// What the password comes to where a request made with it was refused: the password itself
/// is tried, and the household is asked for once more only where the media server takes it.
/// Whichever of the two holds a wrong one, lemonfiber or its adapter, one sign-in more than
/// the refused one is made with it.
///
/// A media server may end the session a request is made in when the same account signs in
/// again, and refuses that request as it refuses a wrong password.
async fn confirmed(administrator: &Administrator, asked: &dyn source::Fills) -> Verdict {
    match held_is_taken(administrator, asked).await {
        Ok(true) => {}
        Ok(false) => return Verdict::Fail(refused(administrator)),
        Err(failure) => return answers::<()>(administrator, &Err(failure)),
    }
    tokio::time::sleep(SETTLING).await;
    let answered = asked.household().await;
    answers(administrator, &answered)
}

/// What the password comes to by what the media server `answered` when asked for what only
/// its administrator is answered.
fn answers<T>(administrator: &Administrator, answered: &Result<T, Failure>) -> Verdict {
    match answered {
        Ok(_) => {
            crate::app::targets::taken_now(&administrator.ctx, &administrator.setting);
            Verdict::Pass { note: None }
        }
        Err(Failure::Unauthorised { .. }) => Verdict::Fail(refused(administrator)),
        Err(Failure::Remembered { .. }) => Verdict::Fail(
            refused(administrator).with_detail(format!("{} {NOT_ASKED_AGAIN}", administrator.name)),
        ),
        Err(_) => unproven(administrator),
    }
}

/// Whether the media server signs its administrator in with the very password held.
async fn held_is_taken(
    administrator: &Administrator,
    asked: &dyn source::Fills,
) -> Result<bool, Failure> {
    let held = recorded_secret(&administrator.ctx, &administrator.setting).unwrap_or_default();
    let account = crate::config::MEDIA_SERVER_ADMIN_USER;
    asked
        .whoever(account, &held, crate::config::PROVING_DEVICE)
        .await
        .map(|signed| signed.is_some())
}

/// The media server did not answer, so the password held is neither taken nor refused.
fn unproven(administrator: &Administrator) -> Verdict {
    Verdict::Unverified {
        reason: format!(
            "{} did not answer with who is in the household, so its administrator's password \
             could not be proven",
            administrator.name
        ),
        remedy: Remedy::new("Check the service is running, then check again")
            .with_detail("lemonfiber ps"),
    }
}

/// The media server refuses every password lemonfiber holds for its administrator, and
/// what gives lemonfiber one that works.
fn refused(administrator: &Administrator) -> Problem {
    let Administrator { name, setting, .. } = administrator;
    let account = crate::config::MEDIA_SERVER_ADMIN_USER;
    let by_hand = Remedy::new(format!(
        "Set a new password for {account} in {name} itself, record it here, and let \
         lemonfiber hand it on"
    ))
    .with_detail(format!(
        "lemonfiber config set {setting} <password>, then lemonfiber seed"
    ));
    let raised = |first| {
        Problem::new(
            ADMINISTRATOR_REFUSED,
            format!("{name} refuses the administrator's password lemonfiber holds"),
            format!(
                "lemonfiber signs in to {name} as {account}, and {name} does not take the \
                 password it holds. Until it holds one that works it cannot invite anybody, \
                 show the household or connect the request service there. {name} itself keeps \
                 running: whoever has an account signs in and watches as before.{}",
                if administrator.on_record == OnRecord::Refused {
                    " This is what it answered when it was last asked: lemonfiber doctor asks \
                     it again."
                } else {
                    ""
                }
            ),
            first,
        )
    };
    if administrator.earlier.is_none() {
        return raised(by_hand);
    }
    raised(
        Remedy::new(format!(
            "Let lemonfiber set the password it holds on {name} again, signing in once with the \
             one it held before"
        ))
        .with_detail(ASK_FOR_REPAIRS),
    )
    .or_try(by_hand)
    .in_state(State::Remediable)
}

#[cfg(test)]
mod tests;
