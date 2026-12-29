//! Talking to Jellyfin, the media server, which lemonfiber holds an administrator's
//! account on rather than a key.

use std::sync::Arc;

use adapter_kit_jellyfin::client::{Dialect, Server};
use lemonfiber_ports::http::Http;

use crate::credential::Holding;

pub(crate) use adapter_kit_jellyfin::client::{item_type, moment};

mod configured;
mod cors;
mod declared;
mod encrypting;
mod furnishing;
mod household;
mod item;
mod keys;
mod library;
mod metering;
mod proxies;
mod recounting;
mod screening;
mod serving;
mod setup;
mod tuning;
mod upkeep;

pub use metering::{Metering, SERIES};
pub use recounting::Happenings;

/// What every failure is blamed on.
pub const SERVICE: &str = "jellyfin";

const AUTHORIZATION_HEADER: &str = "Authorization";

const STARTED: &str = "StartupWizardCompleted";

/// What Jellyfin says in words of its own: a session's token and a sign-in's device in
/// the `MediaBrowser` scheme of its `Authorization` header, and that it answers once its
/// public information says whether its first run is done.
pub struct Speaking;

impl Dialect for Speaking {
    const SERVICE: &str = SERVICE;
    const NAME: &str = "Jellyfin";
    const SIGNING_IN_HEADER: &str = AUTHORIZATION_HEADER;
    const TOKEN_HEADER: &str = AUTHORIZATION_HEADER;

    fn signing_in(device: &str) -> String {
        format!(
            r#"MediaBrowser Client="lemonfiber", Device="lemonfiber", DeviceId="{device}", Version="1""#
        )
    }

    fn carrying(token: &str) -> String {
        format!(r#"MediaBrowser Token="{token}""#)
    }

    fn an_account(_id: &str) -> bool {
        true
    }

    fn answering(body: &str) -> bool {
        serde_json::from_str::<serde_json::Value>(body)
            .is_ok_and(|info| info.get(STARTED).is_some_and(serde_json::Value::is_boolean))
    }
}

/// The family's client, speaking Jellyfin's words.
type Family = Server<Speaking>;

/// A client for one Jellyfin, signing in as the administrator whose credential `held`
/// supplies: the family's client, with what Jellyfin alone keeps beside it.
pub struct Jellyfin {
    server: Family,
    internal_tls: Option<lemonfiber_pinned::Https>,
    recounter: std::sync::OnceLock<lemonfiber_adapter_kit::recounting::Recounter>,
    tried: Option<adapter_kit_jellyfin::opening::Notes>,
    inviting: Option<adapter_kit_jellyfin::inviting::Inviting>,
}

impl std::ops::Deref for Jellyfin {
    type Target = Family;

    fn deref(&self) -> &Family {
        &self.server
    }
}

impl Jellyfin {
    /// The Jellyfin reached at `base` over `http`, signed in to with what `held` supplies.
    #[must_use]
    pub fn new(http: Arc<dyn Http>, base: impl Into<String>, held: Arc<dyn Holding>) -> Self {
        let base = base.into();
        Self {
            internal_tls: encrypting::internal_tls(&base),
            server: Server::new(http, base, held),
            recounter: std::sync::OnceLock::new(),
            tried: None,
            inviting: None,
        }
    }

    /// The same, noting beneath `configuration` each account it makes until it holds its
    /// password.
    #[must_use]
    pub fn inviting_beneath(self, configuration: &std::path::Path) -> Self {
        Self {
            inviting: Some(adapter_kit_jellyfin::inviting::Inviting::in_directory(
                configuration,
            )),
            ..self
        }
    }

    /// Put an account whose making was cut off right, for as long as this runs, saying
    /// through `narrator` what was left of one.
    pub async fn putting_right(
        self: Arc<Self>,
        narrator: Arc<dyn lemonfiber_ports::narration::Narrator>,
    ) {
        if let Some(inviting) = &self.inviting {
            inviting.put_right(self.as_ref(), narrator.as_ref()).await;
        }
    }

    /// The same, reaching Jellyfin's internal TLS port at `at` in place of its own host at
    /// the port it declares.
    #[must_use]
    pub fn with_internal_tls(self, at: lemonfiber_pinned::Https) -> Self {
        Self {
            internal_tls: Some(at),
            ..self
        }
    }
}
