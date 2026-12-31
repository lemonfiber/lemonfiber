//! Which logs say who did what, and so stay out of a bundle unless its operator adds them.
//!
//! Decided by what a service fills and never by what it is called, so one installed tomorrow
//! falls under it by itself; and let in rather than taken out, so one nothing here knows
//! stays out too.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_contract::capabilities as spoken;
use lemonfiber_manifest::Manifest;
use serde::Serialize;

use crate::plugin::Installed;

/// Each capability whose filler deals with the people of the household, and what its log may
/// say of them.
pub const DEALS_WITH_PEOPLE: [(&str, &str); 10] = [
    (
        spoken::media::serve::CAPABILITY,
        "who watched what and when, their account's name, and the address they watched from",
    ),
    (
        spoken::identity::source::CAPABILITY,
        "who signed in and when, and the address they signed in from",
    ),
    (
        spoken::invite::decline::CAPABILITY,
        "who was invited, and the address they answered from",
    ),
    (
        spoken::request::intake::CAPABILITY,
        "who asked for what and when, and the address they asked from",
    ),
    (
        spoken::request::gate::CAPABILITY,
        "who asked for what and when, and the address they asked from",
    ),
    (
        spoken::proxy::front::CAPABILITY,
        "the address of everybody who opened something, and what they opened",
    ),
    (
        spoken::stream::guard::CAPABILITY,
        "the address of everybody who watched something, and what they watched",
    ),
    (
        spoken::status::watch::CAPABILITY,
        "whom it told what, and the addresses it watches",
    ),
    (
        spoken::dashboard::show::CAPABILITY,
        "the address of everybody who opened it, and what it shows being played",
    ),
    (
        spoken::metrics::render::CAPABILITY,
        "the address of everybody who opened it, and what it shows being played",
    ),
];

/// Each capability whose filler deals with nobody of the household, and why its log may go in.
pub const DEALS_WITH_NOBODY: [(&str, &str); 14] = [
    (
        spoken::download::usenet::CAPABILITY,
        "it downloads for a curator",
    ),
    (
        spoken::download::torrent::CAPABILITY,
        "it downloads for a curator",
    ),
    (
        spoken::network::egress::CAPABILITY,
        "it carries the download clients' traffic",
    ),
    (
        spoken::library::curate::CAPABILITY,
        "it is asked by the request service, which names nobody to it",
    ),
    (
        spoken::indexer::search::CAPABILITY,
        "it is asked by a curator",
    ),
    (
        spoken::indexer::proxy::CAPABILITY,
        "it is asked by an indexer manager",
    ),
    (
        spoken::indexer::source::CAPABILITY,
        "it is asked by an indexer manager",
    ),
    (
        spoken::subtitles::fetch::CAPABILITY,
        "it follows a curator's library",
    ),
    (
        spoken::quality::sync::CAPABILITY,
        "it writes a curator's profiles",
    ),
    (
        spoken::archive::extract::CAPABILITY,
        "it unpacks what was downloaded",
    ),
    (
        spoken::torrent::crossseed::CAPABILITY,
        "it reads the torrent client",
    ),
    (
        spoken::release::announce::CAPABILITY,
        "it reads what a tracker announces",
    ),
    (
        spoken::music::curate::CAPABILITY,
        "it is asked by the core, which names nobody to it",
    ),
    (
        spoken::books::curate::CAPABILITY,
        "it is asked by the core, which names nobody to it",
    ),
];

/// What a log may say that comes from a service nothing here knows.
const UNKNOWN: &str = "anything: it fills nothing lemonfiber knows, so nobody can tell";

/// A log that stays out of a bundle, or that its operator added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "BundleLog")]
pub struct Log {
    /// The service it is of.
    pub service: String,
    /// What it may say about the household.
    pub may_say: String,
}

/// What each service known fills, by its id: with a plugin's every other service, since an
/// adapter's log says what the service it stands in front of was asked.
pub(super) fn filled(
    manifest: Option<&Manifest>,
    installed: &[Installed],
) -> BTreeMap<String, BTreeSet<String>> {
    let mut filled: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for service in manifest.iter().flat_map(|manifest| &manifest.services) {
        let fills = service.provides.iter().map(|claim| bare(claim));
        filled.entry(service.id.clone()).or_default().extend(fills);
    }
    for plugin in installed {
        let services = plugin.services.iter();
        let fills: BTreeSet<String> = services
            .flat_map(|placed| placed.provides.iter().chain(&placed.speaks))
            .chain(&plugin.provides)
            .map(|claim| bare(claim))
            .collect();
        for placed in &plugin.services {
            let filled = filled.entry(placed.service.clone()).or_default();
            filled.extend(fills.iter().cloned());
        }
    }
    filled
}

/// The capability `claim` names, without the major and minor it is claimed at.
fn bare(claim: &str) -> String {
    claim.split('@').next().unwrap_or(claim).to_owned()
}

/// Why the log of `service` stays out, where it does: a service that fills nothing known to
/// deal with nobody stays out.
pub(super) fn left_out(service: &str, filled: &BTreeMap<String, BTreeSet<String>>) -> Option<Log> {
    let fills = filled.get(service);
    let fills = |capability: &str| fills.is_some_and(|fills| fills.contains(capability));
    let may_say = DEALS_WITH_PEOPLE
        .iter()
        .find(|(capability, _)| fills(capability))
        .map(|(_, may_say)| *may_say);
    let nobody = || {
        DEALS_WITH_NOBODY
            .iter()
            .any(|(capability, _)| fills(capability))
    };
    let may_say = match may_say {
        Some(may_say) => may_say,
        None if nobody() => return None,
        None => UNKNOWN,
    };
    Some(Log {
        service: service.to_owned(),
        may_say: may_say.to_owned(),
    })
}

/// What a line about what is played says, in any log.
const PLAYING: [&str; 9] = [
    "playback", "playing", "played", "watched", "watching", "scrobbl", "transcod", "viewing",
    "viewed",
];

/// Whether `line` says something of what is played.
pub(super) fn plays(line: &str) -> bool {
    let line = line.to_lowercase();
    PLAYING.iter().any(|word| line.contains(word))
}

#[cfg(test)]
mod tests;
