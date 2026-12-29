//! Emby telling the core what happened: a title added to a library, read from its items
//! newest first, and a problem it raised about itself, read from its activity log, every
//! interval the core asks.

use std::sync::{Arc, Weak};

use adapter_kit_jellyfin::recounting::{self, Activity, Recounted};
use async_trait::async_trait;
use lemonfiber_adapter_kit::recounting::{Entry, History, Recounter};
use lemonfiber_ports::service::{Failure, Heard, Recounting};

use super::{Emby, Speaking};

/// The severities an activity entry is told at.
const RAISED: [&str; 3] = ["Warn", "Error", "Fatal"];

/// The beginnings of the activity types Emby files a member's own doings under, as its
/// notification types name them: an account's, an item's a member marked, and playback.
const ABOUT_MEMBERS: [&str; 3] = ["user.", "item.", "playback."];

/// Said where `events` is asked of an Emby no recounter was handed.
const UNRECOUNTED: &str = "this adapter was started with nowhere to keep its cursor";

impl Emby {
    /// Tell the core what happened through `recounter` from now on, where nothing was
    /// handed before.
    pub fn recounted_by(&self, recounter: Recounter) {
        let _ = self.recounter.set(recounter);
    }
}

#[async_trait]
impl Recounting for Emby {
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

/// Emby's items and activity log as one history, holding Emby without keeping it alive.
pub struct Happenings(pub Weak<Emby>);

impl Happenings {
    /// Emby, while the adapter holds it.
    fn emby(&self) -> Result<Arc<Emby>, Failure> {
        self.0.upgrade().ok_or_else(|| Failure::Unavailable {
            service: super::SERVICE.to_owned(),
        })
    }
}

impl Recounted for Speaking {
    fn entries(start: usize, most: usize) -> String {
        format!("/System/ActivityLog/Entries?StartIndex={start}&Limit={most}")
    }

    fn told(activity: &Activity) -> bool {
        let raised = RAISED.contains(&activity.severity.as_str());
        let unnamed = activity.user.as_deref().is_none_or(str::is_empty)
            && !ABOUT_MEMBERS
                .iter()
                .any(|about| activity.kind.starts_with(about));
        raised && unnamed
    }
}

#[async_trait]
impl History for Happenings {
    async fn newest(&self) -> Result<String, Failure> {
        recounting::newest(&self.emby()?.server).await
    }

    async fn after(&self, cursor: &str) -> Result<Option<Vec<Entry>>, Failure> {
        recounting::after(&self.emby()?.server, cursor).await
    }
}
