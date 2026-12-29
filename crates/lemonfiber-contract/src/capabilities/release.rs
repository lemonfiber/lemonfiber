//! `release.announce`: what an announce watcher is asked, the service that reads trackers'
//! announce channels, holds each release against the operator's filters and delivers a
//! match to its destination.
//!
//! What it watches, what each filter has done, what it holds and what it could not read
//! are read; its filters are read again on the word; a line is replayed for the decision
//! alone, never grabbed; and a known line of a tracker is run through a filter of the test's
//! own, which proves the wiring. The core hands it every destination.

use lemonfiber_ports::service::{
    AnnounceChannel, AnnounceDecision, AnnounceDestination, AnnounceDestinations, AnnounceFilter,
    AnnounceReplay, AnnounceTarget, AnnounceTested, AnnounceUnparsed, Announcing, Credential,
    Handed, HeldMatch, Protocol,
};

use super::NAMED;
use crate::conformance::Placeholder;

/// How long the core waits for a line to be tested: past the watcher holding its filters
/// anew and deciding the line.
pub const TEST_DEADLINE: std::time::Duration = std::time::Duration::from_secs(60);

/// The host the conformance cases hand an announce watcher a destination on.
const DESTINATION_HOST: &str = "conformance-torrent";

/// The port they hand it on.
const DESTINATION_PORT: u16 = 8080;

/// The protocol they hand it in.
const DESTINATION_PROTOCOL: &str = "qbittorrent";

/// The destinations the conformance cases hand the watcher, changing nothing.
fn destinations() -> AnnounceDestinations {
    AnnounceDestinations {
        dry_run: true,
        destinations: vec![AnnounceTarget {
            name: NAMED.to_owned(),
            protocol: Protocol(DESTINATION_PROTOCOL.to_owned()),
            host: DESTINATION_HOST.to_owned(),
            port: DESTINATION_PORT,
            credential: Credential::UserPass {
                username: NAMED.to_owned(),
                password: Placeholder::Minted.written(),
            },
            media_type: None,
        }],
    }
}

crate::contract! {
    /// `release.announce`: an announce watcher.
    pub mod announce = "release.announce" @ 1 holds [
        crate::Held::kept("filters", "Filters and announce channels set by hand"),
        crate::Held::kept("releases", "Its release log"),
    ] {
        impl Announcing {
            /// Each announce channel.
            fn channels() -> Vec<AnnounceChannel> where asks = Asked {};
            /// Each filter.
            fn filters() -> Vec<AnnounceFilter> where asks = Asked {};
            /// Each match held.
            fn held() -> Vec<HeldMatch> where asks = Asked {};
            /// The lines recorded unparsed since it started.
            fn unparsed() -> AnnounceUnparsed where asks = Asked {};
            /// Each download destination's credential.
            fn destinations() -> Vec<AnnounceDestination> where asks = Asked {};
            /// Read the filters again, answering those loaded.
            fn reload() -> Vec<AnnounceFilter> where asks = Asked {};
            /// The decision it makes of a line, grabbing nothing.
            fn replay(refer replayed: &AnnounceReplay as AnnounceReplay) -> AnnounceDecision where asks = Asked {
                replayed: AnnounceReplay {
                    line: NO_RELEASE.to_owned(),
                    tracker: NO_TRACKER.to_owned(),
                    filter: None,
                },
            };
            /// A known line of a tracker run through a filter of the test's own, grabbing nothing.
            fn test_line(str tracker: &str) -> Option<AnnounceTested> where since = 1, deadline = TEST_DEADLINE, asks = Asked { tracker: NO_TRACKER.to_owned() };
            /// Deliver to the destinations given, and no other.
            fn use_destinations(refer given: &AnnounceDestinations as AnnounceDestinations) -> Handed where asks = Asked { given: destinations() };
        }
    }
}

/// An announce line no tracker announced, as every case replaying one asks for it.
const NO_RELEASE: &str = "New Torrent Announcement: <Movies> Name:'No.Such.Release.2026.1080p.x264' uploaded by 'nobody'";

/// A tracker no watcher knows.
const NO_TRACKER: &str = "no-such-tracker";
