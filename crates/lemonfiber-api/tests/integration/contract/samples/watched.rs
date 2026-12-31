//! The samples of what runs beside the stack: the watcher outside it and the automations
//! it runs.

use lemonfiber_core::app::Outcome;
use lemonfiber_core::instant::Instant;

/// What the automations the stack runs beside its services answer with.
pub(super) fn automating() -> Vec<Outcome> {
    vec![
        Outcome::Automations(an_automation()),
        Outcome::CrossSeed(a_cross_seed()),
        Outcome::Announce(an_announce()),
        Outcome::PlaybackStats(playback_stats()),
        Outcome::Metrics(metrics()),
        Outcome::MetricsDashboard(Box::new(a_dashboard())),
        Outcome::ViewingHistory(a_viewing_history()),
        Outcome::Cleanup(Box::new(a_cleanup())),
    ]
}

/// Cleanup awaiting confirmation of a plan holding two episodes of one series, after an
/// apply that removed one file and found another gone already.
fn a_cleanup() -> lemonfiber_core::model::CleanupReport {
    use lemonfiber_core::model::{
        Cleaned, CleanedFile, CleanupApplied, CleanupCandidate, CleanupEvidence, CleanupFile,
        CleanupHeldBack, CleanupPlan, CleanupReport, CleanupRule, CleanupState, CleanupTitle,
        Proof, ProofState,
    };
    use lemonfiber_core::ports::media::Kind;
    use lemonfiber_core::ports::service::EpisodeNumbers;
    CleanupReport {
        state: CleanupState::AwaitingConfirmation,
        proof: Proof {
            state: ProofState::Working,
            checked: Some(1_762_500_300),
            against: "the record of playback, the request service and every curator".to_owned(),
            why: None,
        },
        idle_days: 90,
        refused: None,
        plan: Some(CleanupPlan {
            id: "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08".to_owned(),
            drawn: Instant::from_seconds(1_762_500_000),
            reclaims: 2_400_000_000,
            titles: vec![CleanupTitle {
                curator: "sonarr".to_owned(),
                kind: Kind::Tv,
                id: lemonfiber_core::ports::service::CuratorId::from(7),
                title: "Night Shift".to_owned(),
                candidates: vec![CleanupCandidate {
                    episodes: vec![
                        EpisodeNumbers {
                            season: 1,
                            number: 1,
                        },
                        EpisodeNumbers {
                            season: 1,
                            number: 2,
                        },
                    ],
                    file: CleanupFile {
                        id: lemonfiber_core::ports::service::CuratorId::from(41),
                        path: "/data/media/tv/Night Shift/Season 01/Night Shift - S01E01-E02.mkv"
                            .to_owned(),
                        size: 2_400_000_000,
                    },
                    rule: CleanupRule::PlayedAndIdle,
                    evidence: CleanupEvidence {
                        last_played: Instant::from_seconds(1_754_000_000),
                        finished: 2,
                    },
                }],
            }],
            held_back: vec![CleanupHeldBack {
                titles: vec!["Sintel".to_owned()],
                why: "nobody listened to the media server until 2025-11-07 07:06:40 UTC, and the \
                      media server could not be asked when it was last played"
                    .to_owned(),
                from: Instant::from_seconds(1_770_336_000),
            }],
            limit: Some(
                "the media server was asked whether these titles were played while nobody listened"
                    .to_owned(),
            ),
        }),
        nothing_matches: false,
        applied: Some(CleanupApplied {
            plan: "2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae".to_owned(),
            at: Instant::from_seconds(1_761_000_000),
            files: vec![
                CleanedFile {
                    curator: "radarr".to_owned(),
                    title: "Sintel".to_owned(),
                    path: "/data/media/movies/Sintel (2010)/Sintel.mkv".to_owned(),
                    came_to: Cleaned::Removed,
                    why: None,
                },
                CleanedFile {
                    curator: "radarr".to_owned(),
                    title: "Tears of Steel".to_owned(),
                    path: "/data/media/movies/Tears of Steel (2012)/Tears of Steel.mkv".to_owned(),
                    came_to: Cleaned::AlreadyGone,
                    why: None,
                },
            ],
        }),
        rehearsed: false,
    }
}

/// Playback statistics backfilled and proved, holding one day.
fn playback_stats() -> lemonfiber_core::model::PlaybackStatsReport {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{
        PlaybackBackfill, PlaybackDay, PlaybackReporting, PlaybackState, PlaybackStatsReport,
        Proof, ProofState,
    };
    PlaybackStatsReport {
        state: PlaybackState::Backfilled,
        proof: Proof {
            state: ProofState::Working,
            checked: Some(1_762_500_300),
            against: "the play recorded last".to_owned(),
            why: None,
        },
        hosted: true,
        last_heard: Some(Instant::from_seconds(1_762_500_300)),
        backfill: PlaybackBackfill {
            reporting: PlaybackReporting::Kept,
            horizon: Some(Instant::from_seconds(1_760_000_000)),
            reached: Some(Instant::from_seconds(1_762_400_000)),
            done: true,
            asked: false,
        },
        keep_days: 365,
        days: vec![PlaybackDay {
            day: "2025-11-07".to_owned(),
            plays: 3,
            seconds: 7_260,
        }],
        stale: false,
        history_unread: Some(
            "LEMONFIBER_MEMBER_HISTORY is on or off, and maybe is neither".to_owned(),
        ),
        forgetting: Some(lemonfiber_core::model::HistoryForgetting {
            state: lemonfiber_core::model::Forgetting::Unconfirmed,
            plays: 3,
            cleaned: 2,
            cleanup_from: Some(Instant::from_seconds(1_778_112_000)),
        }),
        deleted: Some(Instant::from_seconds(1_778_112_000)),
        deletion: Some(lemonfiber_core::model::HistoryDeletion::CutOff),
        rehearsed: false,
    }
}

/// The metrics pipeline partial: one exporter up missing a series, one down, one service
/// unmonitored.
fn metrics() -> lemonfiber_core::model::MetricsReport {
    use lemonfiber_core::model::{
        MetricsDashboardStanding, MetricsRenderer, MetricsReport, MetricsState, MetricsTarget,
        Proof, ProofState, TargetState,
    };
    let target = |service: &str, state| MetricsTarget {
        service: service.to_owned(),
        state,
        last_scrape: Some(Instant::from_seconds(1_762_500_300)),
        why: None,
        missing: Vec::new(),
        dropped: 0,
    };
    MetricsReport {
        state: MetricsState::Partial,
        proof: Proof {
            state: ProofState::Unproven,
            checked: Some(1_762_500_300),
            against: "the metrics store and the dashboards generated from the stack, without \
                      asking a renderer whether the numbers reach it"
                .to_owned(),
            why: Some("qbittorrent-exporter did not answer its last scrape".to_owned()),
        },
        hosted: true,
        targets: vec![
            MetricsTarget {
                why: Some(
                    "its exporter did not answer at http://127.0.0.1:49153/metrics".to_owned(),
                ),
                missing: vec!["qbittorrent_up".to_owned()],
                ..target("qbittorrent-exporter", TargetState::Down)
            },
            MetricsTarget {
                missing: vec!["sonarr_queue_total".to_owned()],
                ..target("sonarr-exporter", TargetState::Up)
            },
            MetricsTarget {
                last_scrape: None,
                ..target("sonarr", TargetState::Unmonitored)
            },
        ],
        dashboards: vec![
            MetricsDashboardStanding {
                name: "stack".to_owned(),
                title: "Stack".to_owned(),
                empty: Vec::new(),
                drifted: false,
                address: Some("https://den.local:8443/metrics/stack".to_owned()),
            },
            MetricsDashboardStanding {
                name: "sonarr-exporter".to_owned(),
                title: "sonarr-exporter".to_owned(),
                empty: vec!["sonarr_queue_total".to_owned()],
                drifted: true,
                address: Some("https://den.local:8443/metrics/sonarr-exporter".to_owned()),
            },
        ],
        renderer: Some(MetricsRenderer {
            service: "grafana".to_owned(),
            drifted: vec!["saved".to_owned()],
        }),
        keep_days: 30,
        bytes: 41_943_040,
        projected_bytes: 125_829_120,
        rehearsed: false,
        unaddressed: None,
    }
}

/// The `stack` dashboard drawn over an hour: `up` for one exporter, and a panel that could
/// not be drawn.
fn a_dashboard() -> lemonfiber_core::model::MetricsDashboard {
    use lemonfiber_core::model::{MetricsDashboard, MetricsPanel, MetricsPoint, MetricsSeries};
    MetricsDashboard {
        name: "stack".to_owned(),
        title: "Stack".to_owned(),
        range: 3_600,
        step: 8,
        panels: vec![
            MetricsPanel {
                title: "up".to_owned(),
                query: "up".to_owned(),
                series: vec![MetricsSeries {
                    labels: [
                        ("__name__".to_owned(), "up".to_owned()),
                        ("job".to_owned(), "sonarr-exporter".to_owned()),
                    ]
                    .into(),
                    points: vec![
                        MetricsPoint {
                            at: 1_762_500_292,
                            value: 1.0,
                        },
                        MetricsPoint {
                            at: 1_762_500_300,
                            value: 0.0,
                        },
                    ],
                }],
                why: None,
            },
            MetricsPanel {
                title: "scrape_duration_seconds".to_owned(),
                query: "scrape_duration_seconds".to_owned(),
                series: Vec::new(),
                why: Some("query timed out in expression evaluation".to_owned()),
            },
        ],
    }
}

/// A member's own viewing history: an episode finished and a film part-way through.
fn a_viewing_history() -> lemonfiber_core::model::ViewingHistoryReport {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{Completion, HistoryState, ViewingHistoryReport, WatchedPlay};
    use lemonfiber_core::ports::service::{EpisodeNumbers, Medium};
    ViewingHistoryReport {
        state: HistoryState::Kept,
        begins: Some(Instant::from_seconds(1_760_000_000)),
        plays: vec![
            WatchedPlay {
                title: "Pilot".to_owned(),
                series: Some("Night Shift".to_owned()),
                episode: Some(EpisodeNumbers {
                    season: 1,
                    number: 1,
                }),
                medium: Medium::Episode,
                watched: Instant::from_seconds(1_762_500_000),
                completion: Completion::Finished,
            },
            WatchedPlay {
                title: "Sintel".to_owned(),
                series: None,
                episode: None,
                medium: Medium::Film,
                watched: Instant::from_seconds(1_762_400_000),
                completion: Completion::Partly { percent: 40 },
            },
        ],
        rehearsed: false,
    }
}

/// A watcher whose entry point's monitor watches the stack's own network, beside a
/// heartbeat, an operator's monitor and a service nothing watches.
pub(super) fn a_watcher() -> lemonfiber_core::model::WatcherReport {
    use lemonfiber_core::model::{
        Heartbeat, Unconfigured, WatchPath, WatchState, WatchedTarget, WatcherReport,
    };
    use lemonfiber_core::ports::service::{Covers, MonitorKind};
    WatcherReport {
        watcher: Some("uptime-kuma".to_owned()),
        reachable: true,
        read_at: 1_762_500_300,
        unreachable_because: None,
        monitors: vec![
            WatchedTarget {
                covers: Some(Covers::EntryPoint("seerr".to_owned())),
                name: "Requests".to_owned(),
                kind: MonitorKind::Http,
                state: WatchState::NotReporting,
                since: 1_762_500_000,
                last_reading: Some(1_762_500_000),
                heartbeat: None,
                active: true,
                path: Some(WatchPath::Internal),
                unconfigured: Some(Unconfigured {
                    wanted: "the address the household is handed".to_owned(),
                    watches: "http://seerr:5055".to_owned(),
                    why: "Set DOMAIN to a domain whose addresses point at this machine".to_owned(),
                }),
            },
            WatchedTarget {
                covers: Some(Covers::Job("guard".to_owned())),
                name: "The guard".to_owned(),
                kind: MonitorKind::Heartbeat,
                state: WatchState::Up,
                since: 1_762_500_000,
                last_reading: Some(1_762_500_280),
                heartbeat: Some(Heartbeat {
                    every_s: 60,
                    grace_s: 60,
                    last_check_in: Some(1_762_500_280),
                }),
                active: true,
                path: None,
                unconfigured: None,
            },
            WatchedTarget {
                covers: None,
                name: "The router".to_owned(),
                kind: MonitorKind::Ping,
                state: WatchState::Paused,
                since: 1_762_400_000,
                last_reading: None,
                heartbeat: None,
                active: false,
                path: None,
                unconfigured: None,
            },
        ],
        uncovered: vec![Covers::Service("sonarr".to_owned())],
    }
}

/// A quality sync listed, its read-back not run yet.
fn an_automation() -> lemonfiber_core::model::AutomationsReport {
    use lemonfiber_core::model::{
        Automation, AutomationKind, AutomationsReport, Proof, ProofState,
    };
    AutomationsReport {
        automations: vec![Automation {
            kind: AutomationKind::QualitySync,
            name: "recyclarr".to_owned(),
            proof: Proof {
                state: ProofState::Unproven,
                checked: None,
                against: "sonarr's custom formats and scores".to_owned(),
                why: Some("sonarr: nothing has read the scores it wrote back yet".to_owned()),
            },
        }],
    }
}

/// A subtitle finder proved by a test fetch, one provider rate-limited out of use and one
/// item still missing a wanted language.
pub(super) fn a_subtitle_finder() -> lemonfiber_core::model::SubtitlesReport {
    use lemonfiber_core::model::{
        FetchOutcome, ItemFetched, Proof, ProofState, SubtitleProviderRead, SubtitlesReport,
        SubtitlesState,
    };
    use lemonfiber_core::ports::media::Kind;
    use lemonfiber_core::ports::service::{
        MissingSubtitles, SubtitlePlacement, SubtitleProviderState, SubtitledItem,
    };
    let item = SubtitledItem {
        which: Kind::Tv,
        id: lemonfiber_ports::service::CuratorId::from(7),
        episode: None,
    };
    SubtitlesReport {
        state: SubtitlesState::Ready,
        finder: Some("bazarr".to_owned()),
        languages: vec!["nl".to_owned(), "en".to_owned()],
        providers: vec![
            SubtitleProviderRead {
                name: "podnapisi".to_owned(),
                paid: false,
                account: false,
                state: SubtitleProviderState::Working,
                in_use: true,
            },
            SubtitleProviderRead {
                name: "opensubtitlescom".to_owned(),
                paid: false,
                account: true,
                state: SubtitleProviderState::RateLimited {
                    until: Instant::from_seconds(1_762_503_900),
                },
                in_use: false,
            },
        ],
        missing: vec![MissingSubtitles {
            item: item.clone(),
            languages: vec!["en".to_owned()],
        }],
        proof: Proof {
            state: ProofState::Working,
            checked: Some(1_762_500_300),
            against: "a test fetch for tv item 7".to_owned(),
            why: None,
        },
        fetched: vec![ItemFetched {
            item,
            outcome: FetchOutcome::Fetched {
                placed: vec![SubtitlePlacement {
                    language: "nl".to_owned(),
                    provider: "podnapisi".to_owned(),
                    file: "/data/media/tv/Show/Season 01/Show - S01E01.nl.srt".to_owned(),
                }],
                unfound: Vec::new(),
            },
        }],
        rehearsed: false,
    }
}

/// Cross-seeding proved by a link sharing its source's inode, one pass done with one
/// indexer failing, one item added and another a near miss.
fn a_cross_seed() -> lemonfiber_core::model::CrossSeedReport {
    use lemonfiber_core::model::{
        ClientStanding, CrossSeedReport, CrossSeedState, Proof, ProofState, Searched,
    };
    use lemonfiber_core::ports::service::{
        CredentialTaken, CrossSeedIndexer, CrossSeedLink, CrossSeedMatch, CrossSeedPass,
        IndexerAnswered, IndexerCredential, MatchDecision, MatchedItem,
    };
    CrossSeedReport {
        state: CrossSeedState::Seeding,
        tool: "cross-seed-adapter".to_owned(),
        proof: Proof {
            state: ProofState::Working,
            checked: Some(1_762_500_000),
            against: "a matched item searched again".to_owned(),
            why: None,
        },
        pass: Some(CrossSeedPass {
            started: Instant::from_seconds(1_762_499_000),
            ended: Some(Instant::from_seconds(1_762_499_600)),
            dry_run: false,
            indexers: vec![
                CrossSeedIndexer {
                    name: "IPTorrents".to_owned(),
                    answered: IndexerAnswered::Answered,
                },
                CrossSeedIndexer {
                    name: "TorrentLeech".to_owned(),
                    answered: IndexerAnswered::Failed {
                        why: "the indexer answered 503".to_owned(),
                    },
                },
            ],
        }),
        items: vec![MatchedItem {
            item: "Sintel.2010.1080p.BluRay".to_owned(),
            matches: vec![
                CrossSeedMatch {
                    tracker: "IPTorrents".to_owned(),
                    decision: MatchDecision::Added {
                        link: "/data/torrents/cross-seed/Sintel.2010.1080p.BluRay".to_owned(),
                        kind: CrossSeedLink::Hardlink,
                    },
                },
                CrossSeedMatch {
                    tracker: "TorrentLeech".to_owned(),
                    decision: MatchDecision::NearMiss {
                        difference: "one file more than the local copy holds".to_owned(),
                    },
                },
            ],
        }],
        client: ClientStanding::Accepted,
        indexers: vec![IndexerCredential {
            name: "IPTorrents".to_owned(),
            credential: CredentialTaken::Accepted,
        }],
        unread: Vec::new(),
        searched: Some(Searched::Started),
        testing: true,
        rehearsed: false,
    }
}

/// A filter made in lemonfiber from one that is off, holding a match at its cap.
fn a_filter_kept() -> lemonfiber_core::model::FilterRead {
    use lemonfiber_core::model::{FilterKept, FilterRead, OriginalRead, OriginalState};
    use lemonfiber_core::ports::service::{
        AnnounceFilter, AnnounceFilterSet, AnnounceWants, CapPer, GrabCap, HandedFilter, RuleCap,
    };
    FilterRead {
        filter: AnnounceFilter {
            name: "films".to_owned(),
            enabled: true,
            destination: "qbittorrent".to_owned(),
            cap: Some(GrabCap {
                grabs: 2,
                window: 3_600,
            }),
            grabs: 2,
            capped: true,
            last_matched: Some(Instant::from_seconds(1_762_500_100)),
            set: Some(AnnounceFilterSet {
                id: "4".to_owned(),
                made_as: Some("9f86d081884c7d65".to_owned()),
                exact: true,
                trackers: vec!["IPTorrents".to_owned()],
                wants: AnnounceWants {
                    resolutions: vec!["2160p".to_owned()],
                    ..AnnounceWants::default()
                },
                priority: 0,
                beyond: 0,
                revision: "c1a5".to_owned(),
            }),
        },
        silent: false,
        unlimited: false,
        held: None,
        kept: Some(FilterKept {
            rule: HandedFilter {
                id: "9f86d081884c7d65".to_owned(),
                name: "films".to_owned(),
                enabled: true,
                trackers: vec!["IPTorrents".to_owned()],
                destination: "qbittorrent".to_owned(),
                cap: RuleCap {
                    grabs: 2,
                    per: CapPer::Hour,
                },
                wants: AnnounceWants {
                    resolutions: vec!["2160p".to_owned()],
                    ..AnnounceWants::default()
                },
                priority: 0,
            },
            id: "9f86d081884c7d65".to_owned(),
            revision: "3".to_owned(),
            handed_over: true,
            why: None,
            put_back: Some(Instant::from_seconds(1_762_500_050)),
            original: Some(OriginalRead {
                id: "2".to_owned(),
                name: "films by hand".to_owned(),
                state: OriginalState::Off,
            }),
        }),
    }
}

/// Announce-driven grabbing proved by a replayed line, one channel connected, one filter
/// holding a match at its cap, a line replayed and caught.
fn an_announce() -> lemonfiber_core::model::AnnounceReport {
    use lemonfiber_core::model::{
        AnnounceFiltered, AnnounceReport, AnnounceState, FilterLeaving, Proof, ProofState,
        Reloaded, Replayed,
    };
    use lemonfiber_core::ports::service::{
        AnnounceChannel, AnnounceChannelState, AnnounceChoices, AnnounceDestination,
        ChoiceDestination, CredentialTaken, HeldBecause, HeldMatch,
    };
    AnnounceReport {
        state: AnnounceState::Holding,
        watcher: "autobrr-adapter".to_owned(),
        proof: Proof {
            state: ProofState::Working,
            checked: Some(1_762_500_000),
            against: "the line a filter last matched, replayed".to_owned(),
            why: None,
        },
        channels: vec![AnnounceChannel {
            network: "irc.iptorrents.com".to_owned(),
            name: "#ipt.announce".to_owned(),
            tracker: "IPTorrents".to_owned(),
            state: AnnounceChannelState::Connected,
            last_line: Some(Instant::from_seconds(1_762_500_200)),
        }],
        filters: vec![a_filter_kept()],
        leaving: vec![FilterLeaving {
            id: "2c26b46b68ffc68f".to_owned(),
            name: "series".to_owned(),
            gone: true,
            original: Some("series by hand".to_owned()),
        }],
        choices: Some(AnnounceChoices {
            trackers: vec!["IPTorrents".to_owned()],
            destinations: vec![ChoiceDestination {
                name: "qbittorrent".to_owned(),
                curates: false,
            }],
            resolutions: vec!["1080p".to_owned(), "2160p".to_owned()],
            sources: vec!["WEB-DL".to_owned()],
            codecs: vec!["x265".to_owned()],
        }),
        held: vec![HeldMatch {
            filter: "films".to_owned(),
            release: "Sintel.2010.2160p.WEB".to_owned(),
            because: HeldBecause::Capped,
        }],
        unparsed: 3,
        destinations: vec![AnnounceDestination {
            name: "qbittorrent".to_owned(),
            credential: CredentialTaken::Accepted,
            left: false,
        }],
        unread: Vec::new(),
        reloaded: Some(Reloaded::Loaded { filters: 1 }),
        replayed: Some(Replayed::Caught {
            filter: "films".to_owned(),
        }),
        filtered: Some(AnnounceFiltered::Kept {
            id: "9f86d081884c7d65".to_owned(),
            revision: Some("3".to_owned()),
            takes_everything: false,
            original: None,
            handed_over: true,
            why: None,
        }),
        rehearsed: false,
    }
}

/// A guard that found the data location gone and stopped all but one service.
pub(super) fn a_guard_that_stopped() -> lemonfiber_core::model::SupervisionReport {
    lemonfiber_core::model::SupervisionReport {
        rehearsed: false,
        forms: vec!["media".to_owned()],
        reason: "the data location went away".to_owned(),
        stopped: true,
        services: vec!["sonarr".to_owned()],
        unstopped: vec![lemonfiber_core::model::Unstopped {
            service: "jellyfin".to_owned(),
            because: "it had not stopped after 60 seconds".to_owned(),
        }],
        outside: vec![lemonfiber_core::model::Unguarded {
            service: "prowlarr".to_owned(),
            command: vec!["docker".to_owned(), "stop".to_owned(), "0f1e2d".to_owned()],
        }],
        would: None,
    }
}
