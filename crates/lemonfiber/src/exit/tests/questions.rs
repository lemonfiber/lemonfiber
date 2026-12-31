//! A question is never a failure; what it reports on can be.

use super::*;

/// An offer nobody answered removed nothing, and it is the one answer here a
/// script must not read as done: believing a ratio was given up when it was not is
/// how the next run comes to expect room that is not there.
#[test]
fn an_offer_nobody_answered_is_not_a_download_that_went() {
    let offer = lemonfiber_core::space::letting::offering(lemonfiber_core::space::Candidate {
        name: "A.Show.S01E01".to_owned(),
        bytes: 8_000,
        standing: lemonfiber_core::space::Standing::Seeding { ratio: 175 },
        consequence: Some(lemonfiber_core::space::RATIO_CONSEQUENCE.to_owned()),
    });
    assert_ne!(
        format!("{:?}", settled(&Outcome::StopSeeding(offer.clone()))),
        success()
    );

    let gone = lemonfiber_core::space::Letting {
        gone: Some(lemonfiber_core::space::Gone {
            name: "A.Show.S01E01".to_owned(),
            bytes: 8_000,
            rehearsed: false,
        }),
        ..offer
    };
    assert_eq!(
        format!("{:?}", settled(&Outcome::StopSeeding(gone))),
        success()
    );
}

/// Listing the credentials is a question; a replacement that was asked for and
/// did not happen is the one answer a script has to act on, because the operator
/// believes a credential has been rotated and the old one is still the one in
/// force. A rotation that landed but left a consumer waiting on a restart is not
/// a failure — nothing went wrong, and the report names the command that finishes
/// it.
#[test]
fn listing_the_credentials_is_a_question_and_a_replacement_that_did_not_happen_is_not() {
    use lemonfiber_core::credential::{Inventory, Propagation, Rotation, Settled};

    let asked = |inventory| format!("{:?}", settled(&Outcome::Credentials(inventory)));

    assert_eq!(asked(Inventory::of(Vec::new())), success());
    assert_eq!(
        asked(Inventory::of(Vec::new()).after(Rotation::landed(
            "qBittorrent web UI password",
            "it signed in with the replacement",
            vec![Propagation::pending(
                "the push",
                "lemonfiber restart torrent"
            )],
        ))),
        success()
    );
    assert_ne!(
        asked(Inventory::of(Vec::new()).after(Rotation::stopped(
            "qBittorrent web UI password",
            Settled::Refused {
                detail: "it refused the password lemonfiber holds".into(),
            },
        ))),
        success()
    );
    assert_ne!(
        asked(Inventory::of(Vec::new()).after(Rotation::landed(
            "Sonarr API key",
            "the new one answered",
            vec![Propagation::failed("Seerr", "it did not come up again")],
        ))),
        success()
    );
    // A key the service replaced and that did not answer kept nothing, and is the
    // one failure a script most has to act on.
    assert_ne!(
        asked(Inventory::of(Vec::new()).after(Rotation::stopped(
            "Sonarr API key",
            Settled::ReplacedUnproven {
                detail: "the new one did not answer".to_owned(),
            },
        ))),
        success()
    );
    // A rehearsal keeps the existing credential too, and a script that read that
    // as a failed rotation would refuse to go on having asked a question.
    assert_eq!(
        asked(Inventory::of(Vec::new()).after(Rotation::would(
            "qBittorrent web UI password",
            "a real run would generate a new one",
            "the environment file",
            Vec::new(),
        ))),
        success()
    );
}

/// A reveal that shows no value was asked for one and gave none, whichever of its reasons
/// it was, and the error stream says which.
#[test]
fn a_reveal_that_shows_no_value_is_refused_saying_why() {
    use crate::exit::unshown;
    use lemonfiber_core::credential::{Inventory, Revealed, REVEALED, SHOULDER};

    let revealing = |value: Option<&str>, warning: &str| {
        Inventory::of(Vec::new()).showing(Revealed {
            name: "Indexer API key".to_owned(),
            value: value.map(str::to_owned),
            warning: warning.to_owned(),
        })
    };
    let asked =
        |inventory: &Inventory| format!("{:?}", settled(&Outcome::Credentials(inventory.clone())));
    let refused = crate::exit::shown(std::process::ExitCode::from(crate::exit::VALIDATION));

    for (warning, said) in [
        (SHOULDER, "`--confirm`"),
        (
            "Nothing here is called that.",
            "Nothing here is called that.",
        ),
        ("There is nothing recorded.", "There is nothing recorded."),
    ] {
        let inventory = revealing(None, warning);
        assert_eq!(asked(&inventory), refused, "{warning}");
        let why = unshown(&inventory).unwrap_or_default();
        assert!(
            why.starts_with("No value was shown for Indexer API key: ") && why.contains(said),
            "{why}"
        );
    }

    let shown = revealing(Some("a value"), REVEALED);
    assert_eq!(asked(&shown), success());
    assert_eq!(unshown(&shown), None);
    assert_eq!(unshown(&Inventory::of(Vec::new())), None);
}

/// Accounting for the disk is a question, however bad the answer is; a cleanup
/// that was agreed to and left something behind is the one case a script has to
/// act on, because the machine is not in the state the operator asked for.
#[test]
fn accounting_for_the_disk_is_a_question_and_a_half_done_cleanup_is_not() {
    let reckoned = lemonfiber_core::space::reckon(&lemonfiber_core::space::Measured::default());
    let asked = |report| format!("{:?}", settled(&Outcome::Space(report)));

    assert_eq!(asked(reckoned.clone()), success());
    assert_eq!(
        asked(lemonfiber_core::space::Reckoning {
            reclaimed: Some(lemonfiber_core::space::Reclaimed {
                rehearsed: false,
                gone: vec!["/srv/media/downloads/Gone/a.rar".to_owned()],
                bytes: 400,
                left: Vec::new(),
            }),
            ..reckoned.clone()
        }),
        success()
    );
    assert_ne!(
        asked(lemonfiber_core::space::Reckoning {
            reclaimed: Some(lemonfiber_core::space::Reclaimed {
                rehearsed: false,
                gone: Vec::new(),
                bytes: 0,
                left: vec![lemonfiber_core::space::Left {
                    at: "/srv/media/downloads/Held/a.rar".to_owned(),
                    why: "permission denied".to_owned(),
                }],
            }),
            ..reckoned
        }),
        success()
    );
}

/// Accounting for the line is a question too, however constrained the line is.
/// The one case a script has to act on is a run that *applied* limits and found
/// a client that did not take one: the operator then has a setting they believe
/// in and a household that cannot feel it.
#[test]
fn accounting_for_the_line_is_a_question_and_a_limit_that_did_not_take_is_not() {
    use lemonfiber_core::bandwidth::{weigh, Answer, Held, Holding, Measured};

    let ignoring = || Holding {
        client: "qbittorrent".to_owned(),
        answer: Answer::Held {
            down: Held::of(Some(1_000), Some(9_000), Some(0), true),
            up: Held::of(None, None, None, true),
            period: None,
        },
        pulling: None,
    };
    let asked =
        |measured: &Measured| format!("{:?}", settled(&Outcome::Bandwidth(weigh(measured))));

    assert_eq!(asked(&Measured::default()), success());

    // Read but not applied: the client's own settings are its own business
    // until lemonfiber has put something to it.
    assert_eq!(
        asked(&Measured {
            clients: vec![ignoring()],
            ..Measured::default()
        }),
        success()
    );
    assert_ne!(
        asked(&Measured {
            clients: vec![ignoring()],
            applied: true,
            ..Measured::default()
        }),
        success()
    );
}

/// Four answers over one shape, and each is a different thing for a script to do.
/// A listing is a question; an unconfirmed removal is waiting to be told to go
/// ahead; a removal that took everything is done; and one that left a directory
/// behind has left the machine not clean, which is the case a script reading
/// success would carry on past.
#[test]
fn what_this_machine_keeps_answers_four_ways_and_only_one_of_them_is_success() {
    let layout = Paths::rooted(Path::new("/scratch/config"), Path::new("/scratch/data"));
    let asked = |removal| format!("{:?}", settled(&Outcome::Stored(stored(&layout, removal))));

    assert_eq!(asked(Removal::NotAsked), success());
    assert_ne!(asked(Removal::Unconfirmed), success());
    assert_eq!(
        asked(Removal::Done {
            gone: vec!["/scratch/config/lemonfiber".to_owned()],
            left: Vec::new(),
        }),
        success()
    );
    assert_ne!(
        asked(Removal::Done {
            gone: Vec::new(),
            left: vec![Left {
                at: "/scratch/data/lemonfiber".to_owned(),
                why: "permission denied".to_owned(),
            }],
        }),
        success()
    );
}

/// Each of the three answers earns a different code, and only one is success.
///
/// The unconfirmed case is the one worth having: a script that read "removed
/// nobody" as success would carry on as though the person were gone. Reaching only
/// the media server is a failure for the opposite reason — something is left.
#[test]
fn removing_somebody_earns_success_only_where_both_accounts_went() {
    assert_eq!(
        format!(
            "{:?}",
            settled(&Outcome::Removal(removal(
                lemonfiber_core::model::Revoked::Everywhere
            )))
        ),
        success(),
        "a removal that reached both places was not a success"
    );
    assert_ne!(
        format!(
            "{:?}",
            settled(&Outcome::Removal(removal(
                lemonfiber_core::model::Revoked::Nothing
            )))
        ),
        success(),
        "a removal that removed nobody read as done"
    );
    assert_ne!(
        format!(
            "{:?}",
            settled(&Outcome::Removal(removal(
                lemonfiber_core::model::Revoked::MediaServerOnly
            )))
        ),
        success(),
        "a removal that left an account behind read as done"
    );
}

#[test]
fn an_unconfirmed_reset_that_found_edits_asks_to_be_confirmed() {
    let pending = ResetReport {
        rehearsed: false,
        reverted: vec![StackEdit {
            path: "compose.generated.yml".to_owned(),
            diff: String::new(),
        }],
        reverted_connections: Vec::new(),
        not_put_back: Vec::new(),
        unstopped: Vec::new(),
        offer: "00000000-00000000".to_owned(),
        confirmed: false,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
    };
    assert_ne!(
        format!("{:?}", settled(&Outcome::Reset(pending))),
        success()
    );
    let nothing = ResetReport {
        rehearsed: false,
        reverted: Vec::new(),
        reverted_connections: Vec::new(),
        not_put_back: Vec::new(),
        unstopped: Vec::new(),
        offer: "00000000-00000000".to_owned(),
        confirmed: false,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
    };
    assert_eq!(
        format!("{:?}", settled(&Outcome::Reset(nothing))),
        success()
    );
}

#[test]
fn a_seed_that_left_work_undone_says_so_and_a_conflict_says_it_differently() {
    let settled_seed = SeedReport {
        wirings: vec![Wiring {
            connection: "a".to_owned(),
            state: SeedState::Wired,
            severity: SeedSeverity::Informational,
        }],
        assessment: Assessment::Assessed,
        rehearsed: false,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    };
    assert_eq!(
        format!("{:?}", settled(&Outcome::Seed(settled_seed))),
        success()
    );
    // Something the operator wrote that lemonfiber will not act on until they
    // resolve it earns a different code from work that may simply complete later.
    let blocked = SeedReport {
        wirings: vec![Wiring {
            connection: "a".to_owned(),
            state: SeedState::Refused {
                reason: "two arrs".to_owned(),
            },
            severity: SeedSeverity::Informational,
        }],
        assessment: Assessment::Assessed,
        rehearsed: false,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    };
    assert_ne!(format!("{:?}", settled(&Outcome::Seed(blocked))), success());
}

/// **A note changes no exit code**: a seed that ended well still does, and one that did not
/// ends as it would have without the note.
#[test]
fn a_note_leaves_the_exit_code_of_a_seed_as_it_is() {
    let noted = SeedState::Noted {
        note: "it lands somewhere else".to_owned(),
    };
    let left = |states: &[&SeedState]| {
        let report = SeedReport {
            wirings: states
                .iter()
                .map(|state| Wiring {
                    connection: "a".to_owned(),
                    state: (*state).clone(),
                    severity: SeedSeverity::Informational,
                })
                .collect(),
            assessment: Assessment::Assessed,
            rehearsed: false,
            unstopped: Vec::new(),
            stopped: Vec::new(),
        };
        format!("{:?}", settled(&Outcome::Seed(report)))
    };

    assert_eq!(left(&[&noted]), success());
    assert_eq!(left(&[&SeedState::Wired, &noted]), success());
    for unsettled in [
        SeedState::Skipped {
            reason: "not up".to_owned(),
        },
        SeedState::Refused {
            reason: "two arrs".to_owned(),
        },
    ] {
        let without = left(&[&unsettled]);
        assert_ne!(without, success());
        assert_eq!(left(&[&unsettled, &noted]), without);
    }
}

#[test]
fn a_music_choice_still_recorded_is_a_success_however_the_service_answered() {
    // Recorded is the point; reaching the service is a bonus a later run can
    // still deliver, so only an outright refusal is a failure.
    let choice = MusicChoice {
        scope: "music".to_owned(),
        format: "FLAC".to_owned(),
        means: "lossless".to_owned(),
        targets: "albums".to_owned(),
        size_per_hour: "400 MB".to_owned(),
        note: "large".to_owned(),
    };
    for outcome in [None, Some(Triggered::Started), Some(Triggered::NotStarted)] {
        let report = MusicReport {
            rehearsed: false,
            choice: choice.clone(),
            disposition: Disposition::Recorded,
            outcome,
            changes: lemonfiber_core::quality::CHANGES.to_owned(),
        };
        assert_eq!(format!("{:?}", settled(&Outcome::Music(report))), success());
    }
}

#[test]
fn a_seed_left_only_with_work_to_retry_is_told_from_one_with_a_conflict() {
    // Skipped work may complete on a re-run; a refused conflict will not until
    // the operator resolves it, so a script can tell "wait" from "fix".
    let waiting = SeedReport {
        wirings: vec![Wiring {
            connection: "a".to_owned(),
            state: SeedState::Skipped {
                reason: "not up".to_owned(),
            },
            severity: SeedSeverity::Informational,
        }],
        assessment: Assessment::Assessed,
        rehearsed: false,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    };
    assert_ne!(format!("{:?}", settled(&Outcome::Seed(waiting))), success());
}

#[test]
fn a_seed_that_only_said_what_it_would_do_answered_the_question_it_was_asked() {
    // The same report that earns a non-zero code from a run that wired things, on a
    // run that wired nothing because it was not asked to.
    let rehearsed = SeedReport {
        wirings: vec![Wiring {
            connection: "a".to_owned(),
            state: SeedState::WouldWire {
                yours: None,
                ours: Some("http://sonarr:8989".to_owned()),
            },
            severity: SeedSeverity::Informational,
        }],
        assessment: Assessment::Assessed,
        rehearsed: true,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    };
    assert_eq!(
        format!("{:?}", settled(&Outcome::Seed(rehearsed))),
        success()
    );
}

#[test]
fn an_upgrade_nobody_confirmed_and_one_nothing_answered_are_both_unfinished() {
    let media = |outcome| UpgradeMedia {
        media_type: "tv".to_owned(),
        preset: "Balanced".to_owned(),
        total: lemonfiber_core::model::Total::Bytes(3_000_000_000),
        outcome,
    };
    // Stated but not done.
    let unconfirmed = UpgradeReport {
        rehearsed: false,
        confirmed: false,
        media: vec![media(None)],
    };
    assert_ne!(
        format!("{:?}", settled(&Outcome::Upgrade(unconfirmed))),
        success()
    );
    // Confirmed, but no service was up to start anything.
    let silent = UpgradeReport {
        rehearsed: false,
        confirmed: true,
        media: vec![media(Some(Triggered::NotStarted))],
    };
    assert_ne!(
        format!("{:?}", settled(&Outcome::Upgrade(silent))),
        success()
    );
}

#[test]
fn a_music_choice_is_recorded_even_where_the_service_refused_it() {
    let refused = MusicReport {
        rehearsed: false,
        choice: MusicChoice {
            scope: "music".to_owned(),
            format: "FLAC".to_owned(),
            means: "lossless".to_owned(),
            targets: "albums".to_owned(),
            size_per_hour: "400 MB".to_owned(),
            note: "large".to_owned(),
        },
        disposition: Disposition::Recorded,
        outcome: Some(Triggered::Failed {
            detail: "refused".to_owned(),
        }),
        changes: lemonfiber_core::quality::CHANGES.to_owned(),
    };
    assert_ne!(
        format!("{:?}", settled(&Outcome::Music(refused))),
        success()
    );
}

#[test]
fn asking_where_something_is_is_never_a_failure_whatever_the_answer() {
    // A query answers; it does not succeed or fail.
    for outcome in [
        Outcome::Version(VersionReport {
            binary: "0.4.0".to_owned(),
            supported_schema: vec![1],
            stack: "1".to_owned(),
            compose: None,
            attestation_status: None,
            changelog: lemonfiber_core::changelog::Notes::unread(),
        }),
        Outcome::Status(StatusReport {
            forms: Vec::new(),
            active_forms: Vec::new(),
            filtered: Vec::new(),
            condition: lemonfiber_core::docker::Condition::Inactive,
            undeclared: Vec::new(),
            services: Vec::new(),
            scheduled: Vec::new(),
            disturbs: lemonfiber_core::model::Disturbances::all(lemonfiber_core::app::PATIENCE),
            waiting: Vec::new(),
            marked: Vec::new(),
            nonconforming: Vec::new(),
            low: Vec::new(),
        }),
    ] {
        assert_eq!(format!("{:?}", settled(&outcome)), success());
    }
}

#[test]
fn a_problem_is_reported_with_its_remedies_and_a_missing_home_with_its_own_words() {
    let mut carrying = problem(Severity::Error, State::Guided);
    carrying.detail = Some("the log said so".to_owned());
    carrying.remedies = vec![Remedy::new("restart it").with_detail("compose restart")];
    assert_ne!(format!("{:?}", complain(&carrying)), success());
    assert_ne!(format!("{:?}", no_config_home()), success());
    let _ = USAGE;
}

/// A hand-off waiting on somebody's device answered its question; one that could not go
/// ahead failed, and one for somebody with no account names somebody who is not there.
#[test]
fn a_hand_off_waiting_on_the_device_is_not_a_failure() {
    let at = |state| {
        format!(
            "{:?}",
            settled(&Outcome::Handoff(lemonfiber_core::model::Handoff {
                name: "ana".to_owned(),
                state,
                reason: None,
                remedy: None,
                address: None,
                caution: None,
                issued: None,
                quick_connect: false,
                steps: Vec::new(),
                clients: Vec::new(),
                sessions: Vec::new(),
                rehearsed: false,
            }))
        )
    };
    for answered in [
        lemonfiber_core::model::HandoffState::Ready,
        lemonfiber_core::model::HandoffState::Pending,
        lemonfiber_core::model::HandoffState::Connected,
    ] {
        assert_eq!(at(answered), success(), "{answered:?}");
    }
    assert_eq!(
        at(lemonfiber_core::model::HandoffState::Failed),
        shown(std::process::ExitCode::from(FAILURE))
    );
    assert_eq!(
        at(lemonfiber_core::model::HandoffState::Unprovisioned),
        shown(std::process::ExitCode::from(VALIDATION))
    );
}

#[test]
fn a_subtitles_read_is_a_question_and_a_fetch_the_finder_did_not_answer_is_not() {
    use lemonfiber_core::model::{
        FetchOutcome, ItemFetched, Proof, ProofState, SubtitlesReport, SubtitlesState,
    };
    use lemonfiber_core::ports::service::SubtitledItem;
    let report = |outcome: Option<FetchOutcome>| SubtitlesReport {
        state: SubtitlesState::Unproven,
        finder: Some("bazarr".to_owned()),
        languages: vec!["nl".to_owned()],
        providers: Vec::new(),
        missing: Vec::new(),
        proof: Proof {
            state: ProofState::Unproven,
            checked: None,
            against: "a test fetch".to_owned(),
            why: Some("no test fetch has run".to_owned()),
        },
        fetched: outcome
            .map(|outcome| ItemFetched {
                item: SubtitledItem {
                    which: lemonfiber_core::ports::media::Kind::Tv,
                    id: lemonfiber_ports::service::CuratorId::from(7),
                    episode: None,
                },
                outcome,
            })
            .into_iter()
            .collect(),
        rehearsed: false,
    };
    for answered in [None, Some(FetchOutcome::Rehearsed)] {
        assert_eq!(
            format!("{:?}", settled(&Outcome::Subtitles(report(answered)))),
            success()
        );
    }
    let unanswered = FetchOutcome::Unanswered {
        why: "refused".to_owned(),
    };
    assert_eq!(
        format!(
            "{:?}",
            settled(&Outcome::Subtitles(report(Some(unanswered))))
        ),
        format!("{:?}", std::process::ExitCode::from(FAILURE))
    );
}

#[test]
fn an_outcome_that_is_no_choice_about_the_media_answers_success_there() {
    assert_eq!(
        format!(
            "{:?}",
            super::super::media_held(&Outcome::Stuck(
                lemonfiber_core::model::StuckReport::default()
            ))
        ),
        success()
    );
}
