//! `torrent.crossseed`: what a cross-seed tool is asked, the service that seeds other
//! trackers' torrents describing data the torrent client already holds, from the files on
//! disk.
//!
//! A pass is started and answers at once, and what it decided is read; the tool answers
//! where it links and what it searches, the credentials it holds, and a matched item
//! searched again with the device and inode of its source and its link. The core hands it
//! the torrent client and every indexer's feed.

use lemonfiber_ports::service::{
    Credential, CrossSeedAsked, CrossSeedClient, CrossSeedCredentials, CrossSeedIndexers,
    CrossSeedPass, CrossSeedPaths, CrossSeedProved, CrossSeedStarted, CrossSeeding, Handed,
    MatchedItem, Protocol, TorznabFeed,
};

use super::NAMED;
use crate::conformance::Placeholder;

/// The host the conformance cases hand a cross-seed tool its torrent client on.
const CLIENT_HOST: &str = "conformance-torrent";

/// The port they hand it on: `qBittorrent`'s own.
const CLIENT_PORT: u16 = 8080;

/// The protocol they hand it in.
const CLIENT_PROTOCOL: &str = "qbittorrent";

/// The feed they hand it.
const FEED: &str = "http://conformance-indexer:9696/1/api";

/// The torrent client the conformance cases hand the tool, changing nothing.
fn client() -> CrossSeedClient {
    CrossSeedClient {
        dry_run: true,
        host: CLIENT_HOST.to_owned(),
        port: CLIENT_PORT,
        protocol: Protocol(CLIENT_PROTOCOL.to_owned()),
        credential: Credential::UserPass {
            username: NAMED.to_owned(),
            password: Placeholder::Minted.written(),
        },
    }
}

/// The indexers the conformance cases hand the tool, changing nothing.
fn indexers() -> CrossSeedIndexers {
    CrossSeedIndexers {
        dry_run: true,
        indexers: vec![TorznabFeed {
            name: NAMED.to_owned(),
            url: FEED.to_owned(),
            api_key: Placeholder::Minted.written(),
        }],
    }
}

crate::contract! {
    /// `torrent.crossseed`: a cross-seed tool.
    pub mod crossseed = "torrent.crossseed" @ 1 holds [
        crate::Held::kept("decisions", "Its record of the matches it decided"),
        crate::Held::kept("exclusions", "The exclusions set by hand"),
    ] {
        impl CrossSeeding {
            /// Where it links its matches and each root it searches.
            fn paths() -> CrossSeedPaths where asks = Asked {};
            /// Start one pass, answering at once.
            fn search(value asked: CrossSeedAsked) -> CrossSeedStarted where asks = Asked {
                asked: CrossSeedAsked { dry_run: true },
            };
            /// The last pass, or the one running.
            fn pass() -> Option<CrossSeedPass> where asks = Asked {};
            /// What that pass decided for each local item.
            fn matches() -> Vec<MatchedItem> where asks = Asked {};
            /// The torrent client's credential and each indexer's.
            fn credentials() -> CrossSeedCredentials where asks = Asked {};
            /// A matched item searched again, with its source and its link.
            fn proved() -> Option<CrossSeedProved> where asks = Asked {};
            /// Add matches to the torrent client given.
            fn use_client(refer given: &CrossSeedClient as CrossSeedClient) -> Handed where asks = Asked { given: client() };
            /// Search the indexers given, and no other.
            fn use_indexers(refer given: &CrossSeedIndexers as CrossSeedIndexers) -> Handed where asks = Asked { given: indexers() };
        }
    }
}
