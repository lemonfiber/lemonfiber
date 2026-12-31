use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{
    AnnounceReport, AnnounceState, ClientStanding, CrossSeedReport, CrossSeedState, FilterRead,
    Reloaded, Replayed, Searched,
};
use lemonfiber_core::ports::service::{
    AnnounceChannel, AnnounceChannelState, AnnounceDestination, AnnounceFilter, AnnounceUncaught,
    CredentialTaken, CrossSeedIndexer, CrossSeedLink, CrossSeedMatch, CrossSeedPass, GrabCap,
    HeldBecause, HeldMatch, IndexerAnswered, IndexerCredential, MatchDecision, MatchedItem,
};

use super::{announce, cross_seed};
use crate::render::fixtures::{announcing, crossing};

/// A credential refused for `why`.
fn refused(why: &str) -> CredentialTaken {
    CredentialTaken::Refused {
        why: why.to_owned(),
    }
}

/// One match on `alpha`, decided as `decision`.
fn on_alpha(decision: MatchDecision) -> CrossSeedMatch {
    CrossSeedMatch {
        tracker: "alpha".to_owned(),
        decision,
    }
}

/// One filter to `destination`, named `name`.
fn filter(name: &str, destination: &str, enabled: bool, cap: Option<GrabCap>) -> AnnounceFilter {
    AnnounceFilter {
        name: name.to_owned(),
        enabled,
        destination: destination.to_owned(),
        cap,
        grabs: 1,
        capped: cap.is_some(),
        last_matched: None,
        set: None,
    }
}

#[test]
fn a_rehearsed_pass_says_each_match_each_failure_and_what_halts_additions() {
    let report = CrossSeedReport {
        pass: Some(CrossSeedPass {
            started: Instant::from_seconds(1_800_000_000),
            ended: Some(Instant::from_seconds(1_800_000_600)),
            dry_run: true,
            indexers: vec![
                CrossSeedIndexer {
                    name: "alpha".to_owned(),
                    answered: IndexerAnswered::Failed {
                        why: "timed out".to_owned(),
                    },
                },
                CrossSeedIndexer {
                    name: "beta".to_owned(),
                    answered: IndexerAnswered::Answered,
                },
            ],
        }),
        items: vec![MatchedItem {
            item: "Sintel".to_owned(),
            matches: vec![
                on_alpha(MatchDecision::Added {
                    link: "/links/Sintel.mkv".to_owned(),
                    kind: CrossSeedLink::Hardlink,
                }),
                on_alpha(MatchDecision::WouldAdd),
                on_alpha(MatchDecision::NearMiss {
                    difference: "one file renamed".to_owned(),
                }),
                on_alpha(MatchDecision::Partial {
                    missing: vec!["e01".to_owned(), "e02".to_owned()],
                }),
                on_alpha(MatchDecision::Skipped {
                    why: "excluded".to_owned(),
                }),
                on_alpha(MatchDecision::Refused {
                    source: "/a".to_owned(),
                    link: "/b".to_owned(),
                }),
            ],
        }],
        client: ClientStanding::Halted {
            why: "401 from the client".to_owned(),
        },
        indexers: vec![
            IndexerCredential {
                name: "alpha".to_owned(),
                credential: CredentialTaken::Accepted,
            },
            IndexerCredential {
                name: "beta".to_owned(),
                credential: refused("banned"),
            },
        ],
        searched: Some(Searched::Started),
        testing: true,
        rehearsed: true,
        ..crossing(CrossSeedState::Seeding)
    };

    let said = cross_seed(&report).text();

    for expected in [
        "Rehearsal: a pass asked adds nothing.",
        "A pass started.",
        "Cross-seeding by cross-seed is seeding.",
        "Additions are halted: 401 from the client",
        "The indexer beta refuses its credential: banned",
        "The last pass, a dry run, ran from ",
        "  alpha failed: timed out",
        "Sintel",
        "  alpha: added, linked at /links/Sintel.mkv",
        "  alpha: would add",
        "  alpha: a near miss: one file renamed",
        "  alpha: partial, missing e01, e02",
        "  alpha: skipped: excluded",
        "  alpha: refused: /a and /b are not on one filesystem",
        "Another test is running, so this one did not run",
    ] {
        assert!(said.contains(expected), "{expected} in {said}");
    }
    assert!(!said.contains("The indexer alpha refuses"), "{said}");
    assert!(!said.contains("beta failed"), "{said}");
}

#[test]
fn a_pass_running_or_refused_is_said_as_it_stands() {
    let running = CrossSeedReport {
        pass: Some(CrossSeedPass {
            started: Instant::from_seconds(1_800_000_000),
            ended: None,
            dry_run: false,
            indexers: Vec::new(),
        }),
        searched: Some(Searched::Busy),
        ..crossing(CrossSeedState::Searching)
    };
    let unanswered = CrossSeedReport {
        searched: Some(Searched::Unanswered {
            why: "cross-seed cannot be asked".to_owned(),
        }),
        ..crossing(CrossSeedState::Unproven)
    };

    let busy = cross_seed(&running).text();
    let said = cross_seed(&unanswered).text();

    assert!(busy.contains("A pass is already running, so none started."));
    assert!(busy.contains("A pass, running since "));
    assert!(busy.contains("The torrent client takes its credential."));
    assert!(!busy.contains("Rehearsal"));
    assert!(said.contains("No pass started: cross-seed cannot be asked"));
    assert!(!cross_seed(&crossing(CrossSeedState::Ready))
        .text()
        .contains("pass"));
}

#[test]
fn every_state_cross_seeding_stands_at_is_said_in_words() {
    for (state, word) in [
        (CrossSeedState::Unproven, "not proved yet"),
        (CrossSeedState::Ready, "ready"),
        (CrossSeedState::Searching, "searching"),
        (CrossSeedState::Seeding, "seeding"),
        (CrossSeedState::Degraded, "degraded"),
        (CrossSeedState::NoMatch, "finding no match"),
    ] {
        let said = cross_seed(&crossing(state)).text();
        assert!(
            said.contains(&format!("Cross-seeding by cross-seed is {word}.")),
            "{said}"
        );
    }
}

#[test]
fn a_watcher_says_each_channel_filter_hold_and_refused_destination() {
    let report = AnnounceReport {
        channels: vec![
            AnnounceChannel {
                network: "irc.tracker".to_owned(),
                name: "#announce".to_owned(),
                tracker: "tracker".to_owned(),
                state: AnnounceChannelState::Connected,
                last_line: Some(Instant::from_seconds(1_800_000_000)),
            },
            AnnounceChannel {
                network: "irc.other".to_owned(),
                name: "#other".to_owned(),
                tracker: "other".to_owned(),
                state: AnnounceChannelState::Disconnected,
                last_line: None,
            },
        ],
        filters: vec![
            FilterRead {
                filter: filter(
                    "films",
                    "qbittorrent",
                    true,
                    Some(GrabCap {
                        grabs: 2,
                        window: 3_600,
                    }),
                ),
                silent: true,
                unlimited: false,
                held: None,
                kept: None,
            },
            FilterRead {
                filter: filter("tv", "sabnzbd", false, None),
                silent: false,
                unlimited: false,
                held: None,
                kept: None,
            },
        ],
        held: vec![
            HeldMatch {
                filter: "films".to_owned(),
                release: "Sintel".to_owned(),
                because: HeldBecause::Capped,
            },
            HeldMatch {
                filter: "films".to_owned(),
                release: "Tears".to_owned(),
                because: HeldBecause::Unanswered {
                    destination: "qbittorrent".to_owned(),
                    why: "refused".to_owned(),
                },
            },
        ],
        unparsed: 3,
        destinations: vec![
            AnnounceDestination {
                name: "qbittorrent".to_owned(),
                credential: refused("401"),
                left: false,
            },
            AnnounceDestination {
                name: "transmission".to_owned(),
                credential: refused("403"),
                left: true,
            },
            AnnounceDestination {
                name: "sabnzbd".to_owned(),
                credential: CredentialTaken::Accepted,
                left: false,
            },
        ],
        reloaded: Some(Reloaded::Loaded { filters: 2 }),
        replayed: Some(Replayed::Uncaught {
            filters: vec![AnnounceUncaught {
                filter: "films".to_owned(),
                why: "too small".to_owned(),
            }],
        }),
        ..announcing(AnnounceState::Holding)
    };

    let said = announce(&report).text();

    for expected in [
        "Filters read again: 2 loaded.",
        "The line replayed, nothing grabbed: caught by no filter (films: too small)",
        "Announce grabbing by autobrr is holding at a cap.",
        "#announce on irc.tracker for tracker: connected, last line ",
        "#other on irc.other for other: disconnected, no line yet",
        "Filter films to qbittorrent: enabled, 1 of 2 grabs in 3600 s, holding at its cap, silent",
        "Filter tv to sabnzbd: disabled",
        "Held for films: Sintel, its filter holds at its cap",
        "Held for films: Tears, qbittorrent did not answer: refused",
        "qbittorrent refuses its credential: 401",
        "lemonfiber delivers to transmission no more and left it there",
        "remove it in autobrr if nobody uses it",
        "3 lines left unparsed.",
    ] {
        assert!(said.contains(expected), "{expected} in {said}");
    }
    assert!(!said.contains("sabnzbd refuses"), "{said}");
    assert!(!said.contains("transmission refuses"), "{said}");
}

#[test]
fn every_replay_and_a_reload_unanswered_are_said_in_words() {
    for (replayed, words) in [
        (
            Replayed::Caught {
                filter: "films".to_owned(),
            },
            "caught by films",
        ),
        (Replayed::Unparsed, "the line could not be read"),
        (
            Replayed::Unsupported {
                why: "a replay grabs".to_owned(),
            },
            "it cannot decide a line without grabbing: a replay grabs",
        ),
        (
            Replayed::Unanswered {
                why: "it timed out".to_owned(),
            },
            "not decided: it timed out",
        ),
    ] {
        let report = AnnounceReport {
            reloaded: Some(Reloaded::Unanswered {
                why: "autobrr cannot be asked".to_owned(),
            }),
            replayed: Some(replayed),
            ..announcing(AnnounceState::Ready)
        };
        let said = announce(&report).text();
        assert!(
            said.contains(&format!("The line replayed, nothing grabbed: {words}")),
            "{said}"
        );
        assert!(said.contains("The filters were not read again: autobrr cannot be asked"));
        assert!(!said.contains("unparsed"), "{said}");
    }
}

#[test]
fn every_state_announce_grabbing_stands_at_is_said_in_words() {
    for (state, word) in [
        (AnnounceState::Unproven, "not proved yet"),
        (AnnounceState::Ready, "ready"),
        (AnnounceState::Watching, "watching"),
        (AnnounceState::Holding, "holding at a cap"),
        (AnnounceState::Degraded, "degraded"),
        (AnnounceState::Disconnected, "disconnected"),
    ] {
        let said = announce(&announcing(state)).text();
        assert!(
            said.contains(&format!("Announce grabbing by autobrr is {word}.")),
            "{said}"
        );
        assert!(!said.contains("Filters read again"), "{said}");
    }
}

#[test]
fn a_cross_seed_or_announce_answer_is_said_through_its_own_lines() {
    use lemonfiber_core::app::Outcome;
    let crossed = crossing(CrossSeedState::Ready);
    let announced = announcing(AnnounceState::Watching);

    assert_eq!(
        super::super::beside(&Outcome::CrossSeed(crossed.clone())).text(),
        cross_seed(&crossed).text()
    );
    assert_eq!(
        super::super::beside(&Outcome::Announce(announced.clone())).text(),
        announce(&announced).text()
    );
}

#[test]
fn what_a_change_to_a_filter_came_to_is_said_in_words() {
    use lemonfiber_core::model::AnnounceFiltered;
    let kept = |takes_everything, handed_over| AnnounceFiltered::Kept {
        id: "a".to_owned(),
        revision: None,
        takes_everything,
        original: None,
        handed_over,
        why: (!handed_over).then(|| "it is down".to_owned()),
    };
    let (id, name) = ("a".to_owned(), "films".to_owned());
    let removed = |handed_over| AnnounceFiltered::Removed {
        id: id.clone(),
        name: name.clone(),
        handed_over,
        why: None,
    };
    let takes_over = AnnounceFiltered::TakesOver {
        original: lemonfiber_core::ports::service::AnnounceOriginal {
            id: "7".to_owned(),
            name: name.clone(),
            was_on: true,
        },
        left_behind: 2,
        takes_everything: false,
    };
    let unconfirmed = AnnounceFiltered::Unconfirmed {
        id: id.clone(),
        name: name.clone(),
    };
    for (filtered, rehearsed, words) in [
        (kept(false, true), false, "The filter is kept.\n"),
        (
            kept(false, false),
            false,
            "The filter is kept. The announce watcher does not have the change yet: it is down.",
        ),
        (
            kept(true, false),
            true,
            "The filter would be kept. It takes everything its trackers announce.\n",
        ),
        (removed(true), false, "The filter films is removed.\n"),
        (
            removed(false),
            false,
            "The filter films is removed. The announce watcher does not have the change yet.",
        ),
        (removed(false), true, "The filter films would be removed.\n"),
        (
            takes_over,
            false,
            "switch the original off; it stays in that screen as it is. 2 of its settings do \
             not come along. Add --confirm to go ahead.",
        ),
        (
            unconfirmed,
            false,
            "The filter films is kept. Add --confirm to remove it.",
        ),
    ] {
        let report = AnnounceReport {
            filtered: Some(filtered),
            rehearsed,
            ..announcing(AnnounceState::Ready)
        };
        let said = announce(&report).text();
        assert!(said.contains(words), "{words} in {said}");
    }
}

#[test]
fn a_filter_lemonfiber_keeps_says_what_of_it_the_watcher_does_not_have_and_its_original() {
    use lemonfiber_core::model::{FilterKept, FilterLeaving, OriginalRead, OriginalState};
    let read = |handed_over: bool, state| FilterRead {
        filter: filter("films", "Films", true, None),
        silent: false,
        unlimited: true,
        held: (!handed_over).then(|| "the adapter is down".to_owned()),
        kept: Some(FilterKept {
            rule: (&crate::render::fixtures::announce_rule()).into(),
            id: "a".to_owned(),
            revision: "1".to_owned(),
            handed_over,
            why: handed_over.then(|| "never said".to_owned()),
            put_back: handed_over.then(|| Instant::from_seconds(1_800_000_000)),
            original: Some(OriginalRead {
                id: "7".to_owned(),
                name: "by hand".to_owned(),
                state,
            }),
        }),
    };
    let mut unmade = read(true, OriginalState::Off);
    if let Some(kept) = unmade.kept.as_mut() {
        kept.original = None;
    }
    let mut refused = read(false, OriginalState::Off);
    if let Some(kept) = refused.kept.as_mut() {
        kept.why = Some("the name is taken".to_owned());
    }
    let leaving = |gone, original: Option<&str>| FilterLeaving {
        id: "b".to_owned(),
        name: "series".to_owned(),
        gone,
        original: original.map(str::to_owned),
    };
    let report = AnnounceReport {
        filters: vec![
            read(true, OriginalState::Off),
            read(false, OriginalState::Owed),
            read(true, OriginalState::On),
            read(true, OriginalState::Gone),
            read(true, OriginalState::Unread),
            unmade,
            refused,
        ],
        leaving: vec![
            leaving(true, Some("mine")),
            leaving(false, None),
            leaving(false, Some("mine")),
        ],
        ..announcing(AnnounceState::Ready)
    };
    let said = announce(&report).text();
    for words in [
        "Filter films to Films: enabled, no limit",
        "the announce watcher does not have it yet: the name is taken",
        "  held: the adapter is down",
        "own screen is overwritten",
        "  the announce watcher does not have it yet\n",
        "  put back ",
        "  made from by hand, which is off",
        "which is still to be switched off",
        "which is on\n",
        "which is gone from the announce watcher",
        "which could not be read",
        "mine, which series was made from, is still to be switched on again.",
        "still holds the removed filter series. mine, which it was made from, is switched on again",
        "still holds the removed filter series.\n",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
}

#[test]
fn a_filter_whose_limit_a_burst_can_pass_says_so() {
    let mut held = filter(
        "films",
        "Films",
        true,
        Some(GrabCap {
            grabs: 2,
            window: 3_600,
        }),
    );
    held.set = Some(lemonfiber_core::ports::service::AnnounceFilterSet {
        id: "7".to_owned(),
        made_as: None,
        exact: false,
        trackers: Vec::new(),
        wants: lemonfiber_core::ports::service::AnnounceWants::default(),
        priority: 0,
        beyond: 0,
        revision: String::new(),
    });
    let report = AnnounceReport {
        filters: vec![FilterRead {
            filter: held,
            silent: false,
            unlimited: false,
            held: None,
            kept: None,
        }],
        ..announcing(AnnounceState::Ready)
    };
    let said = announce(&report).text();
    assert!(
        said.contains("a burst of matches can pass its limit"),
        "{said}"
    );
}

/// What could not be read is said, so nothing shown is not taken for nothing there.
#[test]
fn what_could_not_be_read_of_an_automation_is_said() {
    let missing = vec!["the matches held: it did not answer".to_owned()];
    let mut crossed = crossing(CrossSeedState::Ready);
    crossed.unread.clone_from(&missing);
    let mut announced = announcing(AnnounceState::Ready);
    announced.unread = missing;

    for said in [cross_seed(&crossed).text(), announce(&announced).text()] {
        assert!(
            said.contains("Not read: the matches held: it did not answer"),
            "{said}"
        );
    }
}
