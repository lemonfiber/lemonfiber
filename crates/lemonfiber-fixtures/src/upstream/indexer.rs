//! The upstream as an indexer, a curator that pulls indexers, a challenge solver, and a
//! source of indexes.

use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lemonfiber_ports::service::{
    AddsIndexers, Aggregator, AggregatorAt, Aggregators, AppSync, Application, Cookie, Failure,
    Feeding, Identity, IndexerAdded, IndexerRemoval, IndexerRemoved, IndexerUse, Indexers,
    KnownAggregator, KnownSolver, Limits, Protocol, PullsIndexers, RegisteredApplication,
    RemovesIndexers, Solved, SolverAt, Solvers, Solving, Sourcing, TorznabApi, TorznabFeed,
    TorznabIndexer,
};

use super::{Upstream, SERVICE};

#[async_trait]
impl AppSync for Upstream {
    async fn register_application(&self, application: &Application) -> Result<(), Failure> {
        self.tell(format!("register {application:?}"));
        Ok(())
    }
    async fn applications(&self) -> Result<Vec<RegisteredApplication>, Failure> {
        Ok(vec![RegisteredApplication {
            id: "4".to_owned(),
            base_url: "http://films:7878".to_owned(),
        }])
    }
    async fn test_application(&self, held: &RegisteredApplication) -> Result<(), Failure> {
        self.tell(format!("test {held:?}"));
        Err(Failure::Refused {
            service: SERVICE.to_owned(),
            detail: "it does not answer".to_owned(),
        })
    }
    async fn rekey_application(
        &self,
        held: &RegisteredApplication,
        key: &str,
    ) -> Result<(), Failure> {
        self.tell(format!("rekey {held:?} {key}"));
        Ok(())
    }
}

#[async_trait]
impl Indexers for Upstream {
    async fn indexers(&self, now: SystemTime) -> Result<Vec<IndexerUse>, Failure> {
        Ok(vec![IndexerUse {
            name: "a source".to_owned(),
            enabled: true,
            queries: 40,
            failed_queries: 1,
            grabs: 3,
            failed_grabs: 0,
            rested_until: None,
            limits: Some(Limits {
                queries: Some(100),
                grabs: None,
                window: Duration::from_secs(86_400),
            }),
            searched_from: Some(lemonfiber_ports::Instant::of(now)),
            grabbed_from: None,
        }])
    }
}

#[async_trait]
impl Aggregators for Upstream {
    async fn aggregators(&self) -> Result<Vec<KnownAggregator>, Failure> {
        Ok(vec![KnownAggregator {
            id: "1".to_owned(),
            url: "http://aggregator:5076".to_owned(),
            keyed: false,
        }])
    }
    async fn add_aggregator(&self, aggregator: &Aggregator) -> Result<(), Failure> {
        self.tell(format!("aggregator {aggregator:?}"));
        Ok(())
    }
}

#[async_trait]
impl Solvers for Upstream {
    async fn proxies(&self) -> Result<Vec<KnownSolver>, Failure> {
        Ok(vec![KnownSolver {
            id: "3".to_owned(),
            name: "FlareSolverr".to_owned(),
            url: "http://solver:8191".to_owned(),
            protocol: Protocol("flaresolverr".to_owned()),
            tags: vec!["lemonfiber-solver".to_owned()],
        }])
    }
    async fn add_proxy(&self, solver: &SolverAt) -> Result<(), Failure> {
        self.tell(format!("solver {solver:?}"));
        Ok(())
    }
}

#[async_trait]
impl Feeding for Upstream {
    async fn feeds(&self) -> Result<Vec<TorznabFeed>, Failure> {
        self.tell("feeds".to_owned());
        Ok(vec![TorznabFeed {
            name: "a source".to_owned(),
            url: "http://indexer:9696/1/api".to_owned(),
            api_key: "an indexer key".to_owned(),
        }])
    }
}

#[async_trait]
impl PullsIndexers for Upstream {
    async fn aggregators(&self) -> Result<Vec<KnownAggregator>, Failure> {
        Ok(vec![KnownAggregator {
            id: "2".to_owned(),
            url: "http://aggregator:9696".to_owned(),
            keyed: true,
        }])
    }
    async fn add_aggregator(&self, aggregator: &AggregatorAt) -> Result<(), Failure> {
        self.tell(format!("pull from {aggregator:?}"));
        Ok(())
    }
    async fn pull(&self) -> Result<(), Failure> {
        self.tell("again".to_owned());
        Ok(())
    }
}

#[async_trait]
impl Solving for Upstream {
    async fn solve(&self, url: &str) -> Result<Solved, Failure> {
        self.tell(format!("solve {url}"));
        Ok(Solved {
            status: 200,
            url: url.to_owned(),
            user_agent: "Mozilla/5.0".to_owned(),
            cookies: vec![Cookie {
                name: "clearance".to_owned(),
                value: "cleared".to_owned(),
                domain: "indexer.example".to_owned(),
            }],
            page: "<html></html>".to_owned(),
        })
    }
    async fn answers(&self) -> Result<bool, Failure> {
        self.tell("answers".to_owned());
        Ok(true)
    }
}

#[async_trait]
impl AddsIndexers for Upstream {
    async fn add_indexer(&self, indexer: &TorznabIndexer) -> Result<IndexerAdded, Failure> {
        self.tell(format!("indexer {indexer:?}"));
        Ok(IndexerAdded::Added)
    }
}

#[async_trait]
impl RemovesIndexers for Upstream {
    async fn remove_indexer(&self, removal: &IndexerRemoval) -> Result<IndexerRemoved, Failure> {
        self.tell(format!("removed {removal:?}"));
        Ok(IndexerRemoved::Removed)
    }
}

#[async_trait]
impl Sourcing for Upstream {
    async fn identity(&self) -> Result<Identity, Failure> {
        Ok(Identity {
            name: "trackarr".to_owned(),
            version: "1".to_owned(),
        })
    }
    async fn torznab(&self) -> Result<TorznabApi, Failure> {
        self.tell("torznab".to_owned());
        Ok(TorznabApi {
            url: "http://source:3000/api/torznab".to_owned(),
            api_key: "a source key".to_owned(),
            categories: vec![2000, 5000],
        })
    }
}
