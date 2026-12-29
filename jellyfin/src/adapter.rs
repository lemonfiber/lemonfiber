//! What this adapter says it is, and the kit that serves its contracts.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_adapter_kit::exporting::{self, Reading};
use lemonfiber_adapter_kit::recounting::{History, Recounter};
use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release};
use lemonfiber_contract::capabilities::{identity, media};
use lemonfiber_ports::narration::Narrator;

use crate::jellyfin::{Happenings, Jellyfin, Metering, SERVICE};

/// Where Jellyfin answers, by its service id and the port it listens on.
pub const ADDRESS: &str = "http://jellyfin:8096";

/// Where Jellyfin reaches the adapter, by its service id and the port it listens on.
pub const REACHED_AT: &str = "http://jellyfin-adapter:8080";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "Jellyfin";

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

const MEDIA_SERVE_MINOR: u32 = 9;

/// The minor of `identity.source` this adapter answers.
const IDENTITY_MINOR: u32 = 3;

/// What this adapter says it is: the contracts it speaks and the release it supports.
#[must_use]
pub fn about() -> About {
    About {
        speaks: vec![
            format!(
                "{}.{MEDIA_SERVE_MINOR}",
                lemonfiber_contract::spoken(media::serve::CAPABILITY, media::serve::MAJOR)
            ),
            lemonfiber_contract::spoken_at(
                identity::source::CAPABILITY,
                identity::source::MAJOR,
                IDENTITY_MINOR,
            ),
        ],
        upstream: UPSTREAM.to_owned(),
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// Both contracts, served from `jellyfin` under `key`, ready while Jellyfin answers.
#[must_use]
pub fn kit(key: String, jellyfin: Arc<Jellyfin>) -> Kit {
    serving(Kit::new(key, about()), jellyfin)
}

/// Both contracts, served from `jellyfin` under `key`, telling the core what happened
/// with its cursor kept beneath `configuration` and what it says said to `narrator`,
/// and pushed to by Jellyfin at [`REACHED_AT`] where its Webhook plugin is installed.
#[must_use]
pub fn recounting_kit(
    key: String,
    jellyfin: Arc<Jellyfin>,
    configuration: &Path,
    narrator: Arc<dyn Narrator>,
) -> Kit {
    let happenings = Arc::new(Happenings(Arc::downgrade(&jellyfin)));
    let recounter = Recounter::new(
        SERVICE,
        configuration,
        Arc::clone(&happenings) as Arc<dyn History>,
        narrator,
    )
    .pushed_through(happenings, REACHED_AT);
    jellyfin.recounted_by(recounter.clone());
    serving(Kit::new(key, about()).recounted_by(recounter), jellyfin)
}

/// `kit` ready while Jellyfin answers, serving both contracts from `jellyfin` beside what
/// is counted from it.
fn serving(kit: Kit, jellyfin: Arc<Jellyfin>) -> Kit {
    let asked = Arc::clone(&jellyfin);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    let metering = Arc::new(Metering::of(Arc::clone(&jellyfin)));
    let metrics: Reading = Arc::new(move || {
        let metering = Arc::clone(&metering);
        Box::pin(async move { metering.page().await })
    });
    kit.ready_when(ready)
        .answering(exporting::page(metrics))
        .serving(media::serve::served(Arc::clone(&jellyfin)))
        .serving(identity::source::served(jellyfin))
}

#[cfg(test)]
mod tests;
