//! The upstream as an announce watcher.

use async_trait::async_trait;
use lemonfiber_ports::service::{
    AnnounceChannel, AnnounceChannelState, AnnounceChoices, AnnounceDecision, AnnounceDestination,
    AnnounceDestinations, AnnounceFilter, AnnounceFilterSet, AnnounceReplay, AnnounceTested,
    AnnounceUnparsed, AnnounceWants, Announcing, ChoiceDestination, CredentialTaken, Failure,
    FilterSettled, GrabCap, Handed, HandedFilters, HeldBecause, HeldMatch, OriginalStanding,
    OriginalSwitch, SettledFilter, TEST_FILTER,
};
use lemonfiber_ports::Instant;

use super::Upstream;

/// The one filter the watcher holds loaded.
fn films() -> AnnounceFilter {
    AnnounceFilter {
        name: "films".to_owned(),
        enabled: true,
        destination: "qbittorrent".to_owned(),
        cap: Some(GrabCap {
            grabs: 10,
            window: 3_600,
        }),
        grabs: 2,
        capped: false,
        last_matched: Some(Instant::from_seconds(1_800_000_000)),
        set: Some(AnnounceFilterSet {
            id: "7".to_owned(),
            made_as: None,
            exact: false,
            trackers: vec!["IPTorrents".to_owned()],
            wants: AnnounceWants::default(),
            priority: 0,
            beyond: 0,
            revision: "a".to_owned(),
        }),
    }
}

#[async_trait]
impl Announcing for Upstream {
    async fn channels(&self) -> Result<Vec<AnnounceChannel>, Failure> {
        self.tell("channels".to_owned());
        Ok(vec![AnnounceChannel {
            network: "irc.iptorrents.com".to_owned(),
            name: "#ipt.announce".to_owned(),
            tracker: "IPTorrents".to_owned(),
            state: AnnounceChannelState::Connected,
            last_line: Some(Instant::from_seconds(1_800_000_000)),
        }])
    }
    async fn filters(&self) -> Result<Vec<AnnounceFilter>, Failure> {
        self.tell("filters".to_owned());
        Ok(vec![films()])
    }
    async fn held(&self) -> Result<Vec<HeldMatch>, Failure> {
        self.tell("held".to_owned());
        Ok(vec![HeldMatch {
            filter: "films".to_owned(),
            release: "Film.2024.1080p".to_owned(),
            because: HeldBecause::Capped,
        }])
    }
    async fn unparsed(&self) -> Result<AnnounceUnparsed, Failure> {
        self.tell("unparsed".to_owned());
        Ok(AnnounceUnparsed { lines: 3 })
    }
    async fn destinations(&self) -> Result<Vec<AnnounceDestination>, Failure> {
        self.tell("destinations".to_owned());
        Ok(vec![AnnounceDestination {
            name: "qbittorrent".to_owned(),
            credential: CredentialTaken::Accepted,
            left: false,
        }])
    }
    async fn reload(&self) -> Result<Vec<AnnounceFilter>, Failure> {
        self.tell("reload".to_owned());
        Ok(vec![films()])
    }
    async fn replay(&self, replayed: &AnnounceReplay) -> Result<AnnounceDecision, Failure> {
        self.tell(format!("replay {}", replayed.tracker));
        Ok(AnnounceDecision::Caught {
            filter: "films".to_owned(),
        })
    }
    async fn test_line(&self, tracker: &str) -> Result<Option<AnnounceTested>, Failure> {
        self.tell(format!("test_line {tracker}"));
        Ok(Some(AnnounceTested {
            line: "New Torrent: Film.2024.1080p - Category: Movies/HD".to_owned(),
            filter: TEST_FILTER.to_owned(),
            decision: AnnounceDecision::Caught {
                filter: TEST_FILTER.to_owned(),
            },
        }))
    }
    async fn use_destinations(&self, given: &AnnounceDestinations) -> Result<Handed, Failure> {
        self.tell(format!(
            "use_destinations {} {}",
            given.dry_run,
            given.destinations.len()
        ));
        Ok(Handed::OnRestart)
    }
    async fn choices(&self) -> Result<AnnounceChoices, Failure> {
        self.tell("choices".to_owned());
        Ok(AnnounceChoices {
            trackers: vec!["IPTorrents".to_owned()],
            destinations: vec![ChoiceDestination {
                name: "qbittorrent".to_owned(),
                curates: false,
            }],
            ..AnnounceChoices::default()
        })
    }
    async fn use_filters(&self, given: &HandedFilters) -> Result<Vec<SettledFilter>, Failure> {
        self.tell(format!(
            "use_filters {} {}",
            given.dry_run,
            given.filters.len()
        ));
        Ok(given
            .filters
            .iter()
            .map(|one| SettledFilter {
                id: one.id.clone(),
                came_to: FilterSettled::Made,
            })
            .collect())
    }
    async fn switch_original(&self, given: &OriginalSwitch) -> Result<OriginalStanding, Failure> {
        self.tell(format!("switch_original {} {}", given.id, given.enabled));
        Ok(OriginalStanding {
            there: true,
            enabled: given.enabled,
        })
    }
}
