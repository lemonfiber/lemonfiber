//! The two download capabilities: what a Usenet client and a torrent client are asked.
//!
//! Two contracts rather than one with optional parts, because they are two capabilities
//! the vocabulary names apart and asks for apart. They share what any download client
//! answers, and each carries what only its kind has: a Usenet client's provider accounts,
//! a torrent client's seeding and the port it takes peers on.

use lemonfiber_ports::service::{
    Download, Fetching, Filed, Filing, Metering, Moved, Peering, ProviderLogin, Pulling, Rates,
    Seeded, Seeding, Throttled, Throttling, Transfers, UsenetAccount, UsenetAccounts, Wanted,
};

/// The rate, in bytes a second, the conformance cases hold a client to while active.
const RATE: u64 = 1_048_576;

/// The month the conformance cases ask what moved in.
const MONTH: &str = "2026-01";

/// The port the conformance cases have a torrent client take peers on.
const PEER_PORT: u16 = 51_413;

/// What the conformance cases ask a client to file its completed downloads under.
fn filed() -> Vec<Filed> {
    vec![Filed::landing(
        super::NAMED,
        format!("{}/complete/{}", super::FOLDER, super::NAMED),
    )]
}

/// The Usenet login the conformance cases hand a client: a test login at a host no
/// provider answers at, never a real account.
#[must_use]
pub fn provider_login() -> ProviderLogin {
    ProviderLogin {
        host: "news.conformance.invalid".to_owned(),
        port: 563,
        tls: true,
        username: "conformance".to_owned(),
        password: LOGIN_WORD.to_owned(),
    }
}

/// What the conformance login is given as its password: public, and opening no account at
/// any provider.
const LOGIN_WORD: &str = "conformance-login";

/// How many connections the conformance cases have a client give an account it adds.
pub const CONNECTIONS: u32 = 8;

/// A torrent no client holds.
const TORRENT: &str = "conformance-torrent";

/// What the conformance cases ask a client to be held to.
fn wanted() -> Wanted {
    Wanted {
        active: Rates {
            down: Some(RATE),
            up: Some(RATE),
        },
        quiet: Rates {
            down: None,
            up: None,
        },
        window: None,
    }
}

crate::contract! {
    /// `download.usenet`: a Usenet client.
    pub mod usenet = "download.usenet" @ 1 holds [
        crate::Held::kept("transfers", "Transfers in progress and finished"),
    ] {
        impl Transfers {
            /// What it is downloading now.
            fn transfers() -> Vec<Download> where asks = Asked {};
        }
        impl Fetching {
            /// Whether it is fetching.
            fn pulling() -> Pulling where asks = Asked {};
            /// Stop fetching.
            fn stop() -> Pulling where asks = Asked {};
            /// Fetch again.
            fn resume() -> Pulling where asks = Asked {};
        }
        impl Throttling {
            /// The rates it is held to now.
            fn throttled() -> Throttled where asks = Asked {};
            /// Hold it to these rates.
            fn restrain(refer wanted: &Wanted as Wanted) -> Throttled where asks = Asked { wanted: wanted() };
            /// How fast it is moving now.
            fn moving() -> Rates where asks = Asked {};
        }
        impl Metering {
            /// What it moved in one month, `YYYY-MM`.
            fn moved(str month: &str) -> Moved where asks = Asked { month: MONTH.to_owned() };
        }
        impl Filing {
            /// Every category it holds and the completed folder it files each under.
            fn filed() -> Vec<Filed> where agrees = |held| Filed::agreeing(held), asks = Asked {};
            /// File each category's completed downloads under the folder beside it.
            fn file_under(slice folders: &[Filed] as Filed) -> () where asks = Asked { folders: filed() };
        }
        impl UsenetAccounts {
            /// The provider accounts it downloads through.
            fn accounts() -> Vec<UsenetAccount> where asks = Asked {};
            /// Hold the login as the account at its host.
            fn set_provider(refer login: &ProviderLogin as ProviderLogin, value connections: u32) -> () where since = 1, asks = Asked { login: provider_login(), connections: CONNECTIONS };
        }
    }
}

crate::contract! {
    /// `download.torrent`: a torrent client.
    pub mod torrent = "download.torrent" @ 1 holds [
        crate::Held::kept("transfers", "Transfers in progress and finished"),
        crate::Held::kept("seeding", "Torrents seeding"),
    ] {
        impl Transfers {
            /// What it is downloading now.
            fn transfers() -> Vec<Download> where asks = Asked {};
        }
        impl Fetching {
            /// Whether it is fetching.
            fn pulling() -> Pulling where asks = Asked {};
            /// Stop fetching.
            fn stop() -> Pulling where asks = Asked {};
            /// Fetch again.
            fn resume() -> Pulling where asks = Asked {};
        }
        impl Throttling {
            /// The rates it is held to now.
            fn throttled() -> Throttled where asks = Asked {};
            /// Hold it to these rates.
            fn restrain(refer wanted: &Wanted as Wanted) -> Throttled where asks = Asked { wanted: wanted() };
            /// How fast it is moving now.
            fn moving() -> Rates where asks = Asked {};
        }
        impl Metering {
            /// What it moved in one month, `YYYY-MM`.
            fn moved(str month: &str) -> Moved where asks = Asked { month: MONTH.to_owned() };
        }
        impl Seeding {
            /// What it is still seeding.
            fn seeding() -> Vec<Seeded> where asks = Asked {};
            /// Let one completed download go, with its files.
            fn stop_seeding(str name: &str) -> () where asks = Asked { name: TORRENT.to_owned() };
        }
        impl Filing {
            /// Every category it holds and the completed folder it files each under.
            fn filed() -> Vec<Filed> where agrees = |held| Filed::agreeing(held), asks = Asked {};
            /// File each category's completed downloads under the folder beside it.
            fn file_under(slice folders: &[Filed] as Filed) -> () where asks = Asked { folders: filed() };
        }
        impl Peering {
            /// The port it takes peers on, or none.
            fn peer_port() -> Option<u16> where asks = Asked {};
            /// Take peers on a port, or on no forwarded port.
            fn set_peer_port(value port: Option<u16>) -> () where asks = Asked { port: Some(PEER_PORT) };
        }
    }
}
