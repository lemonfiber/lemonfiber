//! `indexer.search`: what an indexer is asked, the service that searches release sources
//! on behalf of the curators it is told about.
//!
//! The applications it searches for, each named by the media it files; the sources it
//! searches and how hard they are used; the aggregators a curator that pulls rather than
//! being pushed to reads from it; the challenge solvers it fetches through; and each
//! indexer's torznab feed, which a cross-seed tool is handed.
//!
//! `indexer.source` is a service serving a Torznab API of its own, which the core hands the
//! indexer search through `add_indexer` so the curators search it as every other indexer,
//! as it hands the operator's own indexer, and takes back out through `remove_indexer`
//! once it no longer offers it.
//!
//! `indexer.pull` beside it is a facet, asked of every curator that speaks it: where it
//! pulls its indexers from, each aggregator named in its native API.
//!
//! `indexer.proxy` is the challenge solver an indexer fetches through: a page fetched
//! past the challenge in front of it, and whether it answers.

use std::time::{Duration, SystemTime};

use lemonfiber_ports::service::{
    AddsIndexers, Aggregator, AggregatorAt, Aggregators, AppSync, Application, ApplicationKind,
    Feeding, Identity, IndexerAdded, IndexerProtocol, IndexerRemoval, IndexerRemoved, IndexerUse,
    Indexers, KnownAggregator, KnownSolver, PROTOCOL_AND_REMOVAL_FROM, Protocol, PullsIndexers,
    RegisteredApplication, RemovesIndexers, Solved, SolverAt, Solvers, Solving, Sourcing,
    TorznabApi, TorznabFeed, TorznabIndexer,
};

use super::{AGGREGATOR, AGGREGATOR_PORT, AGGREGATOR_PROTOCOL, NAMED};
use crate::conformance::Placeholder;

/// Where the conformance cases say the indexer is reached from an application.
const INDEXER_URL: &str = "http://conformance-indexer";

/// Where the conformance cases say an aggregator is reached.
const AGGREGATOR_URL: &str = "http://conformance-aggregator";

/// The moment the conformance cases ask about use at, in seconds after the epoch.
const NOW: u64 = 1_767_225_600;

/// Where the conformance cases say a source's Torznab API is reached.
const SOURCE_URL: &str = "http://conformance-source:3000/api/torznab";

/// The Torznab category the conformance cases say a source serves: movies.
const SOURCE_CATEGORY: u32 = 2000;

/// The host the conformance cases name a site a challenge solver fetches from on.
pub const SITE_HOST: &str = "conformance-site";

/// The port the conformance cases name that site on, where the recorder's stand-in for it
/// answers.
const SITE_PORT: u16 = 58_180;

/// The host the conformance cases name a challenge solver an indexer fetches through on.
pub const SOLVER_HOST: &str = "conformance-solver";

/// The port the conformance cases name that solver on, where the recorder's stand-in for it
/// answers.
const SOLVER_PORT: u16 = 58_191;

/// The API the conformance cases name that solver by, which `FlareSolverr` and Byparr answer.
const SOLVER_PROTOCOL: &str = "flaresolverr";

/// The tag the core tells an indexer a challenge solver under, which sends an indexer site
/// carrying it through the solver.
pub const SOLVER_TAG: &str = "lemonfiber-solver";

/// The tag the core adds an indexer source's Torznab indexer under, which tells the indexer
/// search the core added it.
pub const SOURCE_TAG: &str = "lemonfiber-source";

/// The most a solved page may carry, in bytes.
const PAGE_ANSWER: usize = 8 * crate::client::LARGEST;

/// The statuses a challenge solver refuses a page inside the household with: the site the
/// conformance cases name stands on the recorder's own network, and a solver fetches
/// nothing anywhere but out on the internet.
const INWARD: &[u16] = &[400];

/// How long solving a challenge may take.
const SOLVE_DEADLINE: Duration = Duration::from_secs(60);

/// What answers as the site the conformance cases ask a challenge solver for while it is
/// recorded: one page, unchallenged, which a solver that fetched it would answer with
/// rather than refusing.
#[must_use]
pub fn site_answering() -> lemonfiber_ports::serving::StandIn {
    use lemonfiber_ports::serving::{Host, Hosts, Said};
    lemonfiber_ports::serving::StandIn {
        port: SITE_PORT,
        tls: None,
        hosts: Hosts::Any(Host {
            headers: Vec::new(),
            answers: vec![Said::json(
                "GET",
                "/",
                serde_json::json!({ "name": NAMED }).to_string(),
            )],
        }),
    }
}

/// What answers as the challenge solver the conformance cases tell an indexer about while
/// it is recorded: the solver's answer to the request an indexer tests a solver with, and
/// nothing more.
#[must_use]
pub fn solver_answering() -> lemonfiber_ports::serving::StandIn {
    use lemonfiber_ports::serving::{Host, Hosts, Said};
    lemonfiber_ports::serving::StandIn {
        port: SOLVER_PORT,
        tls: None,
        hosts: Hosts::Any(Host {
            headers: Vec::new(),
            answers: vec![Said::json(
                "POST",
                "/v1",
                serde_json::json!({
                    "status": "ok",
                    "message": "",
                    "solution": {
                        "url": format!("http://{SITE_HOST}:{SITE_PORT}/"),
                        "status": 200,
                        "cookies": [],
                        "userAgent": NAMED,
                        "response": "",
                    },
                })
                .to_string(),
            )],
        }),
    }
}

/// The indexer the conformance cases hand an indexer search, changing nothing: a Usenet
/// one, asked of a search declaring a minor below the protocol's as a torrent one.
fn source_indexer() -> TorznabIndexer {
    TorznabIndexer {
        dry_run: true,
        name: NAMED.to_owned(),
        url: SOURCE_URL.to_owned(),
        api_key: Placeholder::Minted.written(),
        categories: vec![SOURCE_CATEGORY],
        tag: SOURCE_TAG.to_owned(),
        rekey: false,
        protocol: IndexerProtocol::Usenet,
    }
}

/// The indexer the conformance cases ask an indexer search to take back out, changing
/// nothing.
fn source_removal() -> IndexerRemoval {
    IndexerRemoval {
        dry_run: true,
        name: NAMED.to_owned(),
        tag: SOURCE_TAG.to_owned(),
    }
}

/// The application this contract's `applications` case answered first.
fn registered() -> RegisteredApplication {
    let earlier = |pointer: &str| {
        Placeholder::answer(search::CAPABILITY, search::MAJOR, "applications", pointer).written()
    };
    RegisteredApplication {
        id: earlier("/0/id"),
        base_url: earlier("/0/base_url"),
    }
}

crate::contract! {
    /// `indexer.search`: an indexer.
    pub mod search = "indexer.search" @ 1 holds [
        crate::Held::kept("indexers", "Indexers added by hand"),
        crate::Held::kept("search-history", "Search history"),
    ] {
        impl AppSync {
            /// Tell it about an application to search for.
            fn register_application(refer application: &Application as Application) -> () where asks = Asked {
                application: Application {
                    name: NAMED.to_owned(),
                    kind: ApplicationKind::Tv,
                    indexer_url: INDEXER_URL.to_owned(),
                    base_url: crate::capabilities::curator_address(),
                    api_key: Placeholder::Minted.written(),
                },
            };
            /// The applications it already searches for.
            fn applications() -> Vec<RegisteredApplication> where asks = Asked {};
            /// Whether it reaches an application it holds.
            fn test_application(
                refer held: &RegisteredApplication as RegisteredApplication,
            ) -> () where asks = Asked { held: registered() };
            /// Give an application it holds a new key.
            fn rekey_application(
                refer held: &RegisteredApplication as RegisteredApplication,
                str key: &str,
            ) -> () where asks = Asked { held: registered(), key: Placeholder::Minted.written() };
        }
        impl Indexers {
            /// Every source it searches, with how hard each is used as of `now`.
            fn indexers(value now: SystemTime) -> Vec<IndexerUse> where asks = Asked { now: SystemTime::UNIX_EPOCH + Duration::from_secs(NOW) };
        }
        impl Aggregators {
            /// The aggregators it reads from.
            fn aggregators() -> Vec<KnownAggregator> where asks = Asked {};
            /// Read from one more aggregator.
            fn add_aggregator(refer aggregator: &Aggregator as Aggregator) -> () where asks = Asked {
                aggregator: Aggregator {
                    name: NAMED.to_owned(),
                    url: AGGREGATOR_URL.to_owned(),
                    key: Placeholder::Minted.written(),
                },
            };
        }
        impl Solvers {
            /// The challenge solvers it fetches through.
            fn proxies() -> Vec<KnownSolver> where since = 1, asks = Asked {};
            /// Fetch through one more challenge solver, under the tag that sends an indexer
            /// site through it.
            fn add_proxy(refer solver: &SolverAt as SolverAt) -> () where since = 1, asks = Asked {
                solver: SolverAt {
                    name: NAMED.to_owned(),
                    url: format!("http://{SOLVER_HOST}:{SOLVER_PORT}"),
                    protocol: Protocol(SOLVER_PROTOCOL.to_owned()),
                    tag: SOLVER_TAG.to_owned(),
                },
            };
        }
        impl Feeding {
            /// Each enabled indexer's torznab feed, on the stack's network.
            fn feeds() -> Vec<TorznabFeed> where since = 2, secret = &["/*/api_key"], asks = Asked {};
        }
        impl AddsIndexers {
            /// Add an indexer under its tag as its protocol holds it, or bring the one it
            /// holds by that name under the tag to what it is given, leaving one without the
            /// tag as it is.
            fn add_indexer(refer indexer: &TorznabIndexer as TorznabIndexer) -> IndexerAdded where since = 3, asks = Asked { indexer: source_indexer() };
        }
        impl RemovesIndexers {
            /// Remove the indexer it holds by a name under the tag, leaving one without the
            /// tag as it is.
            fn remove_indexer(refer removal: &IndexerRemoval as IndexerRemoval) -> IndexerRemoved where since = PROTOCOL_AND_REMOVAL_FROM, asks = Asked { removal: source_removal() };
        }
    }
}

crate::contract! {
    /// `indexer.source`: a service serving a Torznab API of its own.
    pub mod source = "indexer.source" @ 1 {
        impl Sourcing {
            /// Its own name for itself and the version it reports.
            fn identity() -> Identity where asks = Asked {};
            /// The Torznab API it serves, on the stack's network, its key a credential the
            /// source may issue itself.
            fn torznab() -> TorznabApi where secret = &["/api_key"], asks = Asked {};
        }
    }
}

crate::contract! {
    /// `indexer.pull`: a curator that pulls its indexers from an aggregator.
    pub mod pull = "indexer.pull" @ 1 {
        impl PullsIndexers {
            /// The aggregators it reads its indexers from.
            fn aggregators() -> Vec<KnownAggregator> where asks = Asked {};
            /// Read its indexers from one more aggregator, in that aggregator's native API.
            fn add_aggregator(refer aggregator: &AggregatorAt as AggregatorAt) -> () where asks = Asked {
                aggregator: AggregatorAt {
                    name: NAMED.to_owned(),
                    url: format!("http://{AGGREGATOR}:{AGGREGATOR_PORT}"),
                    protocol: Protocol(AGGREGATOR_PROTOCOL.to_owned()),
                    key: Placeholder::Minted.written(),
                },
            };
            /// Read its indexers again, at once, from every aggregator it already reads from.
            fn pull() -> () where since = 1, asks = Asked {};
        }
    }
}

crate::contract! {
    /// `indexer.proxy`: a challenge solver.
    pub mod proxy = "indexer.proxy" @ 1 {
        impl Solving {
            /// The page at `url`, fetched past whatever challenge stands in front of it.
            fn solve(str url: &str) -> Solved where largest = PAGE_ANSWER, deadline = SOLVE_DEADLINE, secret = &["/cookies/*/value"], refused = INWARD, asks = Asked {
                url: format!("http://{SITE_HOST}:{SITE_PORT}/"),
            };
            /// Whether it answers.
            fn answers() -> bool where asks = Asked {};
        }
    }
}
