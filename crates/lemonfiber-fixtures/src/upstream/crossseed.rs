//! The upstream as a cross-seed tool.

use async_trait::async_trait;
use lemonfiber_ports::service::{
    CredentialTaken, CrossSeedAsked, CrossSeedClient, CrossSeedCredentials, CrossSeedFileTested,
    CrossSeedIndexer, CrossSeedIndexers, CrossSeedLink, CrossSeedMatch, CrossSeedPass,
    CrossSeedPaths, CrossSeedStarted, CrossSeedTestFile, CrossSeedTested, CrossSeeding, Failure,
    Handed, IndexerAnswered, IndexerCredential, MatchDecision, MatchedItem, TestFileMatch,
};
use lemonfiber_ports::Instant;

use super::Upstream;

#[async_trait]
impl CrossSeeding for Upstream {
    async fn paths(&self) -> Result<CrossSeedPaths, Failure> {
        self.tell("paths".to_owned());
        Ok(CrossSeedPaths {
            link_directory: "/data/torrents/cross-seed".to_owned(),
            sources: vec!["/data/torrents/films".to_owned()],
        })
    }
    async fn search(&self, asked: CrossSeedAsked) -> Result<CrossSeedStarted, Failure> {
        self.tell(format!("search {}", asked.dry_run));
        Ok(CrossSeedStarted::Started)
    }
    async fn pass(&self) -> Result<Option<CrossSeedPass>, Failure> {
        self.tell("pass".to_owned());
        Ok(Some(CrossSeedPass {
            started: Instant::from_seconds(1_800_000_000),
            ended: Some(Instant::from_seconds(1_800_000_600)),
            dry_run: false,
            indexers: vec![CrossSeedIndexer {
                name: "IPTorrents".to_owned(),
                answered: IndexerAnswered::Answered,
            }],
        }))
    }
    async fn matches(&self) -> Result<Vec<MatchedItem>, Failure> {
        self.tell("matches".to_owned());
        Ok(vec![MatchedItem {
            item: "Film.2024.1080p".to_owned(),
            matches: vec![CrossSeedMatch {
                tracker: "IPTorrents".to_owned(),
                decision: MatchDecision::Added {
                    link: "/data/torrents/cross-seed/Film.2024.1080p".to_owned(),
                    kind: CrossSeedLink::Hardlink,
                },
            }],
        }])
    }
    async fn credentials(&self) -> Result<CrossSeedCredentials, Failure> {
        self.tell("credentials".to_owned());
        Ok(CrossSeedCredentials {
            client: CredentialTaken::Accepted,
            indexers: vec![IndexerCredential {
                name: "IPTorrents".to_owned(),
                credential: CredentialTaken::Accepted,
            }],
        })
    }
    async fn test_match(&self, turn: u32) -> Result<CrossSeedTested, Failure> {
        self.tell(format!("test_match {turn}"));
        Ok(CrossSeedTested::Matched {
            item: "Film.2024.1080p".to_owned(),
            indexer: "IPTorrents".to_owned(),
            directory: "/data/torrents/films".to_owned(),
        })
    }
    async fn test_file(&self, file: &CrossSeedTestFile) -> Result<CrossSeedFileTested, Failure> {
        self.tell(format!("test_file {}", file.path));
        Ok(CrossSeedFileTested {
            matched: TestFileMatch::Matched,
            left: None,
        })
    }
    async fn use_client(&self, given: &CrossSeedClient) -> Result<Handed, Failure> {
        self.tell(format!(
            "use_client {} {}:{}",
            given.dry_run, given.host, given.port
        ));
        Ok(Handed::Changed)
    }
    async fn use_indexers(&self, given: &CrossSeedIndexers) -> Result<Handed, Failure> {
        self.tell(format!(
            "use_indexers {} {}",
            given.dry_run,
            given.indexers.len()
        ));
        Ok(Handed::Unchanged)
    }
}
