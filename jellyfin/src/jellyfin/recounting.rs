//! Jellyfin telling the core what happened: a title added to a library, read from its
//! items newest first, and a problem it raised about itself, read from its activity log;
//! pushed through its Webhook plugin where that plugin is installed.

use std::sync::{Arc, Weak};

use adapter_kit_jellyfin::recounting::{self, Activity, Recounted};
use async_trait::async_trait;
use lemonfiber_adapter_kit::recounting::{Connection, Entry, History, Recounter};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, Heard, Recounting};
use serde_json::{json, Value};

use super::{Jellyfin, Speaking};

/// The Webhook plugin's id, as Jellyfin lists it.
const WEBHOOK: &str = "71552a5a5c5c4350a2aeebe451a30173";

/// The one destination this adapter keeps in the Webhook plugin.
const DESTINATION: &str = "lemonfiber";

/// The template its destination posts, `{}` in base64: the post is a wake, never read.
const TEMPLATE: &str = "e30=";

/// The levels an activity entry is told at.
const RAISED: [&str; 3] = ["Warning", "Error", "Critical"];

/// The starts of the activity types that name an account or a title, read but never told.
const PERSONAL: [&str; 8] = [
    "Authentication",
    "User",
    "Session",
    "Video",
    "Audio",
    "Playback",
    "LyricDownload",
    "SubtitleDownload",
];

/// Where a plugin answers it is running.
const ACTIVE: &str = "Active";

/// Said where `events` is asked of a Jellyfin no recounter was handed.
const UNRECOUNTED: &str = "this adapter was started with nowhere to keep its cursor";

impl Jellyfin {
    /// Tell the core what happened through `recounter` from now on, where nothing was
    /// handed before.
    pub fn recounted_by(&self, recounter: Recounter) {
        let _ = self.recounter.set(recounter);
    }
}

#[async_trait]
impl Recounting for Jellyfin {
    async fn events(
        &self,
        address: Option<&str>,
        pin: Option<&str>,
        key: Option<&str>,
        every: Option<u32>,
    ) -> Result<Option<Heard>, Failure> {
        let recounter = self
            .recounter
            .get()
            .ok_or_else(|| self.endpoint().refused(UNRECOUNTED))?;
        recounter.events(address, pin, key, every).await
    }
}

/// Jellyfin's items and activity log as one history, and its Webhook plugin as the
/// connection that pushes, holding Jellyfin without keeping it alive.
pub struct Happenings(pub Weak<Jellyfin>);

impl Happenings {
    /// Jellyfin, while the adapter holds it.
    fn jellyfin(&self) -> Result<Arc<Jellyfin>, Failure> {
        self.0.upgrade().ok_or_else(|| Failure::Unavailable {
            service: super::SERVICE.to_owned(),
        })
    }
}

impl Recounted for Speaking {
    fn entries(start: usize, most: usize) -> String {
        format!("/System/ActivityLog/Entries?hasUserId=false&startIndex={start}&limit={most}")
    }

    fn told(activity: &Activity) -> bool {
        let personal = PERSONAL
            .iter()
            .any(|start| activity.kind.starts_with(start));
        RAISED.contains(&activity.severity.as_str()) && !personal
    }
}

impl Jellyfin {
    async fn webhook(&self) -> Result<Option<String>, Failure> {
        let response = self.as_admin(Method::Get, "/Plugins", None).await?;
        let plugins: Vec<Value> = self.endpoint().decode(&response, "a list of plugins")?;
        Ok(plugins.into_iter().find_map(|plugin| {
            let id = plugin.get("Id")?.as_str()?.replace('-', "").to_lowercase();
            let active = plugin.get("Status").and_then(Value::as_str) == Some(ACTIVE);
            (id == WEBHOOK && active).then_some(id)
        }))
    }

    async fn destinations_kept(&self, plugin: &str, ours: Option<Value>) -> Result<(), Failure> {
        let path = format!("/Plugins/{plugin}/Configuration");
        let response = self.as_admin(Method::Get, &path, None).await?;
        let mut configuration: Value = self
            .endpoint()
            .decode(&response, "the Webhook plugin's configuration")?;
        let Some(settings) = configuration.as_object_mut() else {
            return Err(self.misshapen("a Webhook plugin configuration"));
        };
        let mut destinations: Vec<Value> = settings
            .remove("GenericOptions")
            .and_then(|kept| serde_json::from_value(kept).ok())
            .unwrap_or_default();
        destinations.retain(|destination| {
            destination.get("WebhookName").and_then(Value::as_str) != Some(DESTINATION)
        });
        destinations.extend(ours);
        settings.insert("GenericOptions".to_owned(), Value::Array(destinations));
        let response = self
            .as_admin(Method::Post, &path, Some(configuration.to_string()))
            .await?;
        self.endpoint().expect_success(&response)
    }
}

/// The destination this adapter keeps in the Webhook plugin, posting at `at` on each
/// film or episode added and on nothing else.
fn destination(at: &str) -> Value {
    json!({
        "NotificationTypes": ["ItemAdded"],
        "WebhookName": DESTINATION,
        "WebhookUri": at,
        "EnableMovies": true,
        "EnableEpisodes": true,
        "EnableSeries": false,
        "EnableSeasons": false,
        "EnableAlbums": false,
        "EnableSongs": false,
        "EnableVideos": false,
        "SendAllProperties": false,
        "TrimWhitespace": false,
        "SkipEmptyMessageBody": false,
        "EnableWebhook": true,
        "Template": TEMPLATE,
        "UserFilter": [],
        "Headers": [],
        "Fields": [],
    })
}

#[async_trait]
impl History for Happenings {
    async fn newest(&self) -> Result<String, Failure> {
        recounting::newest(&self.jellyfin()?.server).await
    }

    async fn after(&self, cursor: &str) -> Result<Option<Vec<Entry>>, Failure> {
        recounting::after(&self.jellyfin()?.server, cursor).await
    }
}

#[async_trait]
impl Connection for Happenings {
    async fn connected(&self, at: &str) -> Result<bool, Failure> {
        let jellyfin = self.jellyfin()?;
        let Some(plugin) = jellyfin.webhook().await? else {
            return Ok(false);
        };
        jellyfin
            .destinations_kept(&plugin, Some(destination(at)))
            .await
            .map(|()| true)
    }

    async fn disconnected(&self) -> Result<(), Failure> {
        let jellyfin = self.jellyfin()?;
        match jellyfin.webhook().await? {
            Some(plugin) => jellyfin.destinations_kept(&plugin, None).await,
            None => Ok(()),
        }
    }
}
