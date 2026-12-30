//! Quality, configuration, bundles and downloads, as commands.

use super::*;
use lemonfiber::cli::{RawCode, RawInvite, RawRestart};
use lemonfiber_core::app::Automating;
use lemonfiber_core::app::Restarting;
use lemonfiber_core::app::{Gathering, Tracing};
use lemonfiber_core::app::{Inviting, LettingGo};

/// Naming no service restarts whatever the form holds, which is the form alone.
#[test]
fn a_restart_carries_the_one_form_and_only_the_services_named() {
    assert_eq!(
        restarting(RawRestart {
            form: "media".to_owned(),
            services: vec!["sonarr".to_owned()],
            offer: Some("1a2b3c4d".to_owned()),
        }),
        Command::Restart(Restarting {
            forms: vec!["media".to_owned()],
            services: vec!["sonarr".to_owned()],
            offer: Some("1a2b3c4d".to_owned()),
        })
    );
    assert_eq!(
        restarting(RawRestart {
            form: "media".to_owned(),
            services: Vec::new(),
            offer: None,
        }),
        Command::Restart(Restarting {
            forms: vec!["media".to_owned()],
            services: Vec::new(),
            offer: None,
        })
    );
}

/// The words are the title, and the search happens only where it was asked for.
///
/// A term typed unquoted arrives as words and is one title again; the flag is what
/// separates a trace that reads from one that spends a real search.
#[test]
fn a_trace_joins_its_words_and_searches_only_when_asked() {
    assert_eq!(
        traced(&["the".to_owned(), "wire".to_owned()], Some(2), true),
        Command::Trace(Tracing {
            term: "the wire".to_owned(),
            season: Some(2),
            searching: true,
        })
    );
    assert_eq!(
        traced(&["dune".to_owned()], None, false),
        Command::Trace(Tracing {
            term: "dune".to_owned(),
            season: None,
            searching: false,
        })
    );
}

#[test]
fn each_configuration_action_becomes_its_own_command() {
    assert_eq!(
        configuration(ConfigAction::Get {
            key: "DATA_ROOT".to_owned()
        }),
        Command::ConfigGet {
            key: "DATA_ROOT".to_owned()
        }
    );
    assert_eq!(
        configuration(ConfigAction::Set {
            key: "DATA_ROOT".to_owned(),
            value: "/srv".to_owned(),
            confirm: false,
            wait: false
        }),
        Command::ConfigSet(Setting::to("DATA_ROOT", "/srv"))
    );
    // The agreement carried through rather than acted on here: a change staged
    // for want of one is what the core answers with, not something a translation
    // could decide.
    assert_eq!(
        configuration(ConfigAction::Set {
            key: "DATA_ROOT".to_owned(),
            value: "/srv".to_owned(),
            confirm: true,
            wait: false
        }),
        Command::ConfigSet(Setting::to("DATA_ROOT", "/srv").agreed(true))
    );
    // And the offer to wait carried through the same way: what waiting means is
    // the core's answer for every surface, not something a translation decides.
    assert_eq!(
        configuration(ConfigAction::Set {
            key: "LEMONFIBER_TORRENT".to_owned(),
            value: "off".to_owned(),
            confirm: false,
            wait: true
        }),
        Command::ConfigSet(
            Setting::to("LEMONFIBER_TORRENT", "off").waiting(Waiting::ForTheDownloads)
        )
    );
    assert_eq!(configuration(ConfigAction::Show), Command::ConfigShow);
}

#[test]
fn showing_and_reapplying_the_quality_choice_need_no_argument() {
    assert_eq!(
        quality(QualityCommand::Show),
        Ok(Command::Quality(QualityAction::Show))
    );
    assert_eq!(
        quality(QualityCommand::Reapply),
        Ok(Command::Quality(QualityAction::Reapply))
    );
    assert_eq!(
        quality(QualityCommand::Sync),
        Ok(Command::Quality(QualityAction::Sync))
    );
}

#[test]
fn a_release_is_explained_for_tv_or_movies_and_nothing_else() {
    assert_eq!(
        quality(QualityCommand::Explain {
            release: "Show.S01E01".to_owned(),
            media_type: "tv".to_owned(),
        }),
        Ok(Command::Quality(QualityAction::Explain {
            kind: lemonfiber_core::ports::media::Kind::Tv,
            release: "Show.S01E01".to_owned(),
        }))
    );
    assert_eq!(
        quality(QualityCommand::Explain {
            release: "Album".to_owned(),
            media_type: "music".to_owned(),
        }),
        Err(crate::exit::USAGE)
    );
}

#[test]
fn a_preset_can_be_set_for_everything_or_for_one_media_type() {
    let everything = quality(QualityCommand::Set {
        preset: "balanced".to_owned(),
        media_type: None,
        confirm: false,
    });
    assert!(matches!(
        everything,
        Ok(Command::Quality(QualityAction::Set {
            preset: Preset::Balanced,
            media_type: None,
            confirm: false
        }))
    ));
    let television = quality(QualityCommand::Set {
        preset: "maximum".to_owned(),
        media_type: Some("tv".to_owned()),
        confirm: true,
    });
    assert!(matches!(
        television,
        Ok(Command::Quality(QualityAction::Set {
            preset: Preset::Maximum,
            confirm: true,
            ..
        }))
    ));
}

#[test]
fn a_music_format_is_its_own_command_rather_than_a_preset() {
    // Music has no resolution, so it is set by format and reaches the service
    // asynchronously — a different command, not a variant of the same one.
    assert!(matches!(
        quality(QualityCommand::Set {
            preset: "lossless".to_owned(),
            media_type: Some("music".to_owned()),
            confirm: false,
        }),
        Ok(Command::QualityMusic {
            format: Format::Lossless
        })
    ));
}

#[test]
fn upgrading_existing_content_is_its_own_command() {
    // It reaches the services asynchronously rather than recording a choice, so
    // it is not a quality action but a command of its own.
    assert_eq!(
        quality(QualityCommand::Upgrade { confirm: true }),
        Ok(Command::QualityUpgrade { confirm: true })
    );
}

#[test]
fn a_preset_or_media_type_this_build_does_not_know_is_a_usage_error() {
    // Named rather than guessed at: the operator gets to see what was expected.
    for (preset, media_type) in [
        ("gorgeous", None),
        ("balanced", Some("audiobooks".to_owned())),
        ("mp3", Some("music".to_owned())),
    ] {
        assert_eq!(
            quality(QualityCommand::Set {
                preset: preset.to_owned(),
                media_type,
                confirm: false,
            }),
            Err(USAGE)
        );
    }
}

#[test]
fn a_bundle_asked_for_at_a_shell_goes_where_the_shell_is() {
    // The one thing this decides that a browser's request cannot: a shell has a
    // filesystem in front of it, so a bundle with no path named goes beside the
    // operator rather than into a directory they would have to be told about.
    let asked = Asked {
        write: true,
        logs: 12,
        filenames: true,
        reveal: vec!["INDEXER_KEY".to_owned()],
        confirm: true,
        out: None,
    };
    assert_eq!(
        bundling(asked),
        Command::Support(Gathering {
            write: true,
            wanted: Wanted::asked(12, Filenames::Shown, vec!["INDEXER_KEY".to_owned()], true),
            dest: Destination::Beside,
        })
    );
}

#[test]
fn a_bundle_told_where_to_go_goes_there() {
    let asked = Asked {
        write: true,
        logs: 50,
        filenames: false,
        reveal: Vec::new(),
        confirm: false,
        out: Some(std::path::PathBuf::from("/tmp/bundle.tar.gz")),
    };
    assert!(matches!(
        bundling(asked),
        Command::Support(Gathering {
            dest: Destination::At(path),
            ..
        }) if path == std::path::Path::new("/tmp/bundle.tar.gz")
    ));
}

/// One invitation, told what to do about unrated content or told nothing.
fn offering(unrated: Option<RawUnrated>) -> Command {
    invitation(RawInvite {
        name: "ana".to_owned(),
        allowance: RawAllowance {
            libraries: vec!["Films".to_owned()],
            age_limit: Some(12),
            unrated,
        },
        code: RawCode::default(),
    })
}

/// The same invitation as it reaches the core, told what to do or told nothing.
fn reaching(unrated: Option<Unrated>) -> Command {
    Command::Invite(Inviting {
        name: "ana".to_owned(),
        allowance: Allowance {
            libraries: vec!["Films".to_owned()],
            age_limit: Some(12),
            unrated,
        },
        confirm: true,
        with_code: false,
    })
}

/// The other word reaches the other answer, so the two cannot be one flag read
/// twice — the case above carries the first, and each has to reach its own.
#[test]
fn the_other_word_reaches_the_other_answer() {
    assert_eq!(
        offering(Some(RawUnrated::Allow)),
        reaching(Some(Unrated::LetThrough))
    );
}

/// Saying nothing about unrated content carries nothing.
///
/// Leaving the flag out is not choosing to let it through; it is saying nothing,
/// which leaves the answer to whatever a restriction carries by default. A value
/// written here for a word nobody typed would be this surface deciding on the
/// household's behalf.
#[test]
fn saying_nothing_about_unrated_content_carries_nothing() {
    assert_eq!(offering(None), reaching(None));
}

/// The download every stopping case here names.
const HELD: &str = "A.Show.S01E01";

/// Named alone, it asks what stopping it would cost and agrees to nothing.
#[test]
fn a_download_named_alone_asks_what_stopping_it_would_cost() {
    assert_eq!(
        letting(HELD.to_owned(), None),
        Command::StopSeeding(LettingGo {
            download: HELD.to_owned(),
            agreement: None
        })
    );
}

/// The offer typed back is the agreement the core compares against what stands.
#[test]
fn the_offer_typed_back_is_the_agreement_the_core_compares() {
    assert_eq!(
        letting(HELD.to_owned(), Some("3f2a1b9c".to_owned())),
        Command::StopSeeding(LettingGo {
            download: HELD.to_owned(),
            agreement: Some("3f2a1b9c".to_owned())
        })
    );
}

/// An empty answer is no answer, rather than one the core goes and fails to match.
#[test]
fn an_empty_answer_is_no_answer_at_all() {
    assert_eq!(
        letting(HELD.to_owned(), Some("   ".to_owned())),
        Command::StopSeeding(LettingGo {
            download: HELD.to_owned(),
            agreement: None
        })
    );
}

/// Asking about what is hosted is a reading, and only the words underneath change it.
#[test]
fn a_bare_word_reads_and_does_not_install_anything() {
    assert_eq!(hosting(None), Command::Hosting(Keeping::Read));
}

/// Both of the two long commands are reachable through one word, and the guard
/// carries the forms it was named against.
#[test]
fn either_of_them_can_be_installed_and_taken_back_again() {
    assert_eq!(
        hosting(Some(HostingCommand::Install {
            what: Kept::Watch,
            forms: vec!["tv".to_owned()],
        })),
        Command::Hosting(Keeping::Install {
            what: Hostable::Watch,
            forms: vec!["tv".to_owned()],
        })
    );
    assert_eq!(
        hosting(Some(HostingCommand::Install {
            what: Kept::Expiring,
            forms: Vec::new(),
        })),
        Command::Hosting(Keeping::Install {
            what: Hostable::Expiring,
            forms: Vec::new(),
        })
    );
    assert_eq!(
        hosting(Some(HostingCommand::Remove {
            what: Taken::Kept(Kept::Watch)
        })),
        Command::Hosting(Keeping::Remove {
            what: Hostable::Watch
        })
    );
    assert_eq!(
        hosting(Some(HostingCommand::Remove {
            what: Taken::Kept(Kept::Expiring)
        })),
        Command::Hosting(Keeping::Remove {
            what: Hostable::Expiring
        })
    );
    assert_eq!(
        hosting(Some(HostingCommand::Remove {
            what: Taken::Kept(Kept::Upkeep)
        })),
        Command::Hosting(Keeping::Remove {
            what: Hostable::Upkeep
        })
    );
}

/// Each command this machine can keep running is installed and taken back by its own name.
#[test]
fn every_command_this_machine_keeps_is_taken_by_the_name_the_core_gives_it() {
    use clap::ValueEnum as _;

    for what in lemonfiber_core::app::HOSTABLE {
        let Ok(typed) = Kept::from_str(what.name(), false) else {
            unreachable!("the command line takes {}", what.name());
        };
        assert_eq!(
            hosting(Some(HostingCommand::Install {
                what: typed,
                forms: Vec::new(),
            })),
            Command::Hosting(Keeping::Install {
                what,
                forms: Vec::new(),
            })
        );
        assert_eq!(
            hosting(Some(HostingCommand::Remove {
                what: Taken::Kept(typed)
            })),
            Command::Hosting(Keeping::Remove { what })
        );
    }
    assert_eq!(
        Kept::value_variants().len(),
        lemonfiber_core::app::HOSTABLE.len()
    );
}

#[test]
fn a_bare_queue_reads_and_only_heal_runs_a_pass() {
    assert_eq!(queue(None), Command::Queue(Queueing::Read));
    assert_eq!(
        queue(Some(QueueCommand::Heal)),
        Command::Queue(Queueing::Heal)
    );
}

/// Showing and proving name nothing; a fetch names one item by its media type and the
/// curator's own id, or none for every item missing a language, and a media type that is
/// not one is refused.
#[test]
fn a_subtitles_command_names_the_one_item_it_fetches_for() {
    use lemonfiber::cli::SubtitlesCommand;
    use lemonfiber_core::app::SubtitlesAction;
    use lemonfiber_core::ports::media::Kind;
    use lemonfiber_core::ports::service::SubtitledItem;
    assert_eq!(
        crate::translate::subtitles(SubtitlesCommand::Show),
        Ok(Command::Subtitles(SubtitlesAction::Show))
    );
    assert_eq!(
        crate::translate::subtitles(SubtitlesCommand::Prove),
        Ok(Command::Subtitles(SubtitlesAction::Prove))
    );
    assert_eq!(
        crate::translate::subtitles(SubtitlesCommand::Languages),
        Ok(Command::Subtitles(SubtitlesAction::Languages))
    );
    assert_eq!(
        crate::translate::subtitles(SubtitlesCommand::Fetch {
            media_type: None,
            item_id: None,
        }),
        Ok(Command::Subtitles(SubtitlesAction::Fetch { item: None }))
    );
    assert_eq!(
        crate::translate::subtitles(SubtitlesCommand::Fetch {
            media_type: Some("movies".to_owned()),
            item_id: Some("42".to_owned()),
        }),
        Ok(Command::Subtitles(SubtitlesAction::Fetch {
            item: Some(SubtitledItem {
                which: Kind::Movies,
                id: lemonfiber_ports::service::CuratorId::from(42),
                episode: None,
            }),
        }))
    );
    assert_eq!(
        crate::translate::subtitles(SubtitlesCommand::Fetch {
            media_type: Some("music".to_owned()),
            item_id: Some("42".to_owned()),
        }),
        Err(crate::exit::USAGE)
    );
}

#[test]
fn the_watcher_and_the_automations_are_each_their_own_read() {
    use lemonfiber::cli::Beside;
    assert_eq!(
        crate::translate::beside(Beside::Automations),
        Command::Automations(Automating::List)
    );
    assert_eq!(crate::translate::beside(Beside::Watcher), Command::Watcher);
}

#[test]
fn each_cross_seed_and_announce_command_reaches_the_core_as_its_action() {
    use lemonfiber::cli::{AnnounceCommand, Beside, CrossSeedCommand};
    use lemonfiber_core::app::{AnnounceAction, CrossSeedAction};
    for (asked, action) in [
        (CrossSeedCommand::Show, CrossSeedAction::Show),
        (CrossSeedCommand::Search, CrossSeedAction::Search),
        (CrossSeedCommand::Prove, CrossSeedAction::Prove),
    ] {
        assert_eq!(
            crate::translate::beside(Beside::CrossSeed(asked)),
            Command::Automations(Automating::CrossSeed(action))
        );
    }
    let replay = AnnounceCommand::Replay {
        line: "New Torrent: Sintel".to_owned(),
        tracker: "tracker".to_owned(),
        filter: Some("films".to_owned()),
    };
    for (asked, action) in [
        (AnnounceCommand::Show, AnnounceAction::Show),
        (AnnounceCommand::Reload, AnnounceAction::Reload),
        (AnnounceCommand::Prove, AnnounceAction::Prove),
        (
            replay,
            AnnounceAction::Replay {
                line: "New Torrent: Sintel".to_owned(),
                tracker: "tracker".to_owned(),
                filter: Some("films".to_owned()),
            },
        ),
    ] {
        assert_eq!(
            crate::translate::beside(Beside::Announce(asked)),
            Command::Automations(Automating::Announce(action))
        );
    }
}

#[test]
fn each_playback_stats_command_reaches_the_core_as_its_action() {
    use lemonfiber::cli::{Beside, PlaybackStatsCommand};
    use lemonfiber_core::app::PlaybackStatsAction;
    for (asked, action) in [
        (PlaybackStatsCommand::Show, PlaybackStatsAction::Show),
        (
            PlaybackStatsCommand::Backfill,
            PlaybackStatsAction::Backfill,
        ),
        (PlaybackStatsCommand::Prove, PlaybackStatsAction::Prove),
        (
            PlaybackStatsCommand::Forget { confirm: true },
            PlaybackStatsAction::Forget { confirm: true },
        ),
        (
            PlaybackStatsCommand::Forget { confirm: false },
            PlaybackStatsAction::Forget { confirm: false },
        ),
        (PlaybackStatsCommand::Record, PlaybackStatsAction::Record),
    ] {
        assert_eq!(
            crate::translate::beside(Beside::PlaybackStats(asked)),
            Command::Automations(Automating::PlaybackStats(action))
        );
    }
}

#[test]
fn each_cleanup_command_reaches_the_core_as_its_action_with_the_plan_it_confirms() {
    use lemonfiber::cli::{Beside, CleanupCommand};
    use lemonfiber_core::app::CleanupAction;
    let id = "a".repeat(64);
    for (asked, action) in [
        (CleanupCommand::Show, CleanupAction::Show),
        (CleanupCommand::Plan, CleanupAction::Plan),
        (
            CleanupCommand::Apply { id: id.clone() },
            CleanupAction::Apply { id: id.clone() },
        ),
        (CleanupCommand::Prove, CleanupAction::Prove),
    ] {
        assert_eq!(
            crate::translate::beside(Beside::Cleanup(asked)),
            Command::Automations(Automating::Cleanup(action))
        );
    }
}

#[test]
fn each_metrics_command_reaches_the_core_as_its_action() {
    use lemonfiber::cli::{Beside, MetricsCommand};
    use lemonfiber_core::app::MetricsAction;
    for (asked, action) in [
        (MetricsCommand::Show, MetricsAction::Show),
        (MetricsCommand::Scrape, MetricsAction::Scrape),
        (MetricsCommand::Regenerate, MetricsAction::Regenerate),
        (MetricsCommand::Prove, MetricsAction::Prove),
    ] {
        assert_eq!(
            crate::translate::beside(Beside::Metrics(asked)),
            Command::Automations(Automating::Metrics(action))
        );
    }
}

/// What `lemonfiber announce filter` with `line` after it reaches the core as.
fn filter_asked(line: &[&str]) -> Option<lemonfiber_core::app::AnnounceAction> {
    use clap::Parser as _;
    use lemonfiber::cli::{Cli, Request};
    let whole = ["lemonfiber", "announce", "filter"].iter().chain(line);
    match Cli::try_parse_from(whole).ok()?.command? {
        Request::Beside(asked) => match crate::translate::beside(asked) {
            Command::Automations(Automating::Announce(action)) => Some(action),
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn a_filter_is_made_from_the_command_line_with_everything_named_of_it() {
    use lemonfiber_core::app::{AnnounceAction, DraftedFilter, DraftedLimit, FilterAction};
    use lemonfiber_core::ports::service::AnnounceWants;
    let one = |value: &str| vec![value.to_owned()];
    let line = [
        "add",
        "films",
        "--destination",
        "Films",
        "--off",
        "--limit",
        "5/day",
        "--tracker",
        "a",
        "--word",
        "b",
        "--without",
        "c",
        "--title",
        "d",
        "--year",
        "2010",
        "--resolution",
        "1080p",
        "--source",
        "WEB-DL",
        "--codec",
        "x265",
        "--group",
        "e",
        "--without-group",
        "f",
        "--category",
        "g",
        "--smallest",
        "1KiB",
        "--largest",
        "1MiB",
        "--freeleech",
        "--priority",
        "-3",
    ];
    let expected = DraftedFilter {
        name: "films".to_owned(),
        enabled: false,
        trackers: one("a"),
        destination: "Films".to_owned(),
        limit: Some(DraftedLimit {
            grabs: 5.into(),
            per: "day".to_owned(),
        }),
        wants: AnnounceWants {
            words: one("b"),
            without: one("c"),
            titles: one("d"),
            years: vec![2010],
            resolutions: one("1080p"),
            sources: one("WEB-DL"),
            codecs: one("x265"),
            groups: one("e"),
            without_groups: one("f"),
            smallest: Some(1024),
            largest: Some(1024 * 1024),
            categories: one("g"),
            freeleech: true,
        },
        priority: -3,
    };
    assert_eq!(
        filter_asked(&line),
        Some(AnnounceAction::Filter(FilterAction::Save {
            drafted: Box::new(expected),
            replaces: None,
            confirm: false,
        }))
    );
    for unread in [["--limit", "five"], ["--smallest", "big"]] {
        let line = [["add", "films"], ["--destination", "Films"], unread].concat();
        assert_eq!(filter_asked(&line), None);
    }
}

#[test]
fn a_filter_is_shown_changed_in_part_switched_and_removed_from_the_command_line() {
    use lemonfiber_core::app::{AnnounceAction, FilterAction, FilterChange, Wanting, Which};
    let films = || Which::Name("films".to_owned());
    let switch = |enabled| FilterAction::Switch {
        which: films(),
        revision: None,
        enabled,
    };
    let remove = |confirm| FilterAction::Remove {
        which: films(),
        revision: None,
        confirm,
    };
    let edit = FilterAction::Amend {
        name: "films".to_owned(),
        change: Box::new(FilterChange {
            name: Some("movies".to_owned()),
            wants: Wanting {
                freeleech: Some(false),
                ..Wanting::default()
            },
            ..FilterChange::default()
        }),
        confirm: false,
    };
    assert_eq!(filter_asked(&["show"]), Some(AnnounceAction::Show));
    for (line, action) in [
        (vec!["on", "films"], switch(true)),
        (vec!["off", "films"], switch(false)),
        (vec!["remove", "films"], remove(false)),
        (vec!["remove", "films", "--confirm"], remove(true)),
        (
            vec!["edit", "films", "--rename", "movies", "--freeleech=false"],
            edit,
        ),
    ] {
        assert_eq!(filter_asked(&line), Some(AnnounceAction::Filter(action)));
    }
}

#[test]
fn every_condition_of_a_filter_is_taken_away_from_the_command_line() {
    use lemonfiber_core::app::{AnnounceAction, Condition, FilterAction, FilterChange, Wanting};
    let conditions = [
        ("word", Condition::Words),
        ("without", Condition::Without),
        ("title", Condition::Titles),
        ("year", Condition::Years),
        ("resolution", Condition::Resolutions),
        ("source", Condition::Sources),
        ("codec", Condition::Codecs),
        ("group", Condition::Groups),
        ("without-group", Condition::WithoutGroups),
        ("category", Condition::Categories),
        ("smallest", Condition::Smallest),
        ("largest", Condition::Largest),
        ("freeleech", Condition::Freeleech),
    ];
    let mut line = vec!["edit", "films", "--confirm"];
    line.extend(conditions.iter().flat_map(|(word, _)| ["--clear", *word]));
    let expected = FilterAction::Amend {
        name: "films".to_owned(),
        change: Box::new(FilterChange {
            wants: Wanting {
                cleared: conditions.iter().map(|(_, condition)| *condition).collect(),
                ..Wanting::default()
            },
            ..FilterChange::default()
        }),
        confirm: true,
    };
    assert_eq!(filter_asked(&line), Some(AnnounceAction::Filter(expected)));
}
