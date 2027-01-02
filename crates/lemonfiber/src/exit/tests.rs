use lemonfiber_core::app::Outcome;
use lemonfiber_core::doctor::Overall;
use lemonfiber_core::model::WalkthroughReport;
use lemonfiber_core::model::{
    Disposition, DoctorReport, LifecycleReport, MusicChoice, MusicReport, QualityReport,
    ResetReport, Revoked, StackEdit, StatusReport, Triggered, UpgradeMedia, UpgradeReport,
    VersionReport, WizardReport,
};
use lemonfiber_core::reconfigure::Stance;
use lemonfiber_core::seed::{
    Assessment, Report as SeedReport, Severity as SeedSeverity, State as SeedState, Wiring,
};
use lemonfiber_core::stored::{Left, Removal, stored};
use lemonfiber_core::walkthrough::{Shape, State as WalkState};
use lemonfiber_core::wizard::{Phase, Step};
use lemonfiber_error::{Code, Problem, Remedy, Severity, State};

use lemonfiber_core::config::paths::Paths;
use std::path::Path;

use super::{
    FAILURE, USAGE, VALIDATION, complain, exit_code, no_config_home, settled, shown, success,
};

/// A problem of the given severity and state.
fn problem(severity: Severity, state: State) -> Problem {
    let mut problem = Problem::new(
        Code::new("TEST"),
        "it broke",
        "nothing imports",
        Remedy::new("restart it"),
    );
    problem.severity = severity;
    problem.state = state;
    problem
}

fn a_wizard() -> WizardReport {
    WizardReport {
        rehearsed: false.into(),
        offered: true,
        phase: Phase::InProgress,
        at: Step::DataLocation,
        asks: true,
        house: lemonfiber_core::wizard::House::default(),
        unanswered: Vec::new(),
        ready_for_review: false,
        plan: Vec::new(),
        written: Vec::new(),
        setup: lemonfiber_core::model::SetUp::None,
        storage: None,
        proof: None,
        guard: Vec::new(),
    }
}

fn lifecycle(status: Option<i32>) -> LifecycleReport {
    LifecycleReport {
        status,
        compose_said: None,
        down: Vec::new(),
        ..crate::render::fixtures::a_lifecycle(
            "up",
            crate::render::fixtures::a_plan("tv", Vec::new()),
        )
    }
}

#[test]
fn a_problem_the_operator_wrote_is_told_apart_from_one_they_can_only_report() {
    // The code decides, not the severity: a script branches on *why* rather than
    // on how loudly. Something the operator wrote earns VALIDATION, something
    // outside lemonfiber earns PREFLIGHT, and the rest is a plain failure.
    let coded = |code| {
        let mut it = problem(Severity::Error, State::Guided);
        it.code = code;
        exit_code(&it)
    };
    assert_eq!(
        coded(lemonfiber_error::codes::stack::STACK_INVALID),
        VALIDATION
    );
    // A file that will not parse and a name this build does not know are both
    // things the operator wrote, and a script that has to fix its own input
    // learns nothing from the same code it gets for a service being down.
    assert_eq!(
        coded(lemonfiber_error::codes::stack::STACK_MALFORMED),
        VALIDATION
    );
    assert_eq!(
        coded(lemonfiber_error::codes::stack::STACK_UNRECOGNISED),
        VALIDATION
    );
    // A stack whose files are not laid out as the contract says is the operator's own
    // writing too.
    assert_eq!(
        coded(lemonfiber_error::codes::stack::STACK_UNASSEMBLED),
        VALIDATION
    );
    assert_eq!(
        coded(lemonfiber_error::codes::config::CONFIG_UNREADABLE),
        VALIDATION
    );
    assert_eq!(
        coded(lemonfiber_error::codes::docker::ENGINE_UNREACHABLE),
        super::PREFLIGHT
    );
    assert_eq!(
        coded(lemonfiber_error::codes::life::NEVER_SETTLED),
        lemonfiber_error::codes::Leaves::NeverSettled.exit()
    );
    assert_eq!(coded(Code::new("SOMETHING-ELSE")), FAILURE);
}

#[test]
fn a_diagnosis_exits_on_what_it_found_rather_than_on_having_run() {
    // A script runs `doctor` precisely to learn whether the stack is healthy, so
    // reporting success when nothing could be verified is the falsehood this
    // product exists to avoid.
    for (overall, healthy) in [
        (Overall::Healthy, true),
        (Overall::Degraded, true),
        (Overall::Broken, false),
        (Overall::Unknown, false),
    ] {
        let code = settled(&Outcome::Doctor(DoctorReport {
            rehearsed: false,
            overall,
            findings: Vec::new(),
        }));
        assert_eq!(format!("{code:?}") == success(), healthy, "{overall:?}");
    }
}

#[test]
fn a_start_that_compose_did_not_carry_out_is_not_a_success() {
    // Waiting for services to become usable happens only where Compose exited
    // zero, so a failed start raises no problem at all. Without the status as the
    // verdict, a script could not tell a stack that came up from one that never
    // started.
    assert_eq!(
        shown(settled(&Outcome::from(lifecycle(Some(0))))),
        success()
    );
    for status in [Some(1), Some(137), None] {
        assert_ne!(
            shown(settled(&Outcome::from(lifecycle(status)))),
            success(),
            "{status:?}"
        );
    }
}

#[test]
fn a_start_that_left_a_part_unclaimed_exits_as_its_refusal_and_one_left_running_fails() {
    let mut unclaimed = lifecycle(Some(0));
    unclaimed.first.unclaimed = vec![lemonfiber_core::model::Unclaimed {
        service: "trackarr".to_owned(),
        adapter: Some("trackarr-adapter".to_owned()),
        why: "nobody holds it".into(),
    }];
    assert_eq!(
        shown(settled(&Outcome::from(unclaimed))),
        shown(std::process::ExitCode::from(
            lemonfiber_error::codes::leaves(lemonfiber_error::codes::life::UNCLAIMED_STOPPED)
                .exit()
        ))
    );
    let mut unstopped = lifecycle(Some(0));
    unstopped.first.unstopped = vec![lemonfiber_core::model::Unstopped {
        service: "trackarr".to_owned(),
        because: "the engine is gone".to_owned(),
    }];
    assert_ne!(shown(settled(&Outcome::from(unstopped.clone()))), success());
    unstopped.first.unclaimed = vec![lemonfiber_core::model::Unclaimed {
        service: "trackarr".to_owned(),
        adapter: Some("trackarr-adapter".to_owned()),
        why: "nobody holds it".into(),
    }];
    assert_eq!(
        shown(settled(&Outcome::from(unstopped.clone()))),
        shown(std::process::ExitCode::from(FAILURE))
    );
    unstopped.first.unstopped = vec![lemonfiber_core::model::Unstopped {
        service: "sonarr".to_owned(),
        because: "a proof it owed did not hold, and it would not stop".to_owned(),
    }];
    assert_eq!(
        shown(settled(&Outcome::from(unstopped))),
        shown(std::process::ExitCode::from(
            lemonfiber_error::codes::leaves(lemonfiber_error::codes::life::UNCLAIMED_STOPPED)
                .exit()
        )),
        "a proof's stop that failed leaves the refusal as it is"
    );
}

/// **A start whose service did not stay up fails**, although the command that started it
/// succeeded.
#[test]
fn a_start_whose_service_did_not_stay_up_does_not_succeed() {
    let mut fell = lifecycle(Some(0));
    assert_eq!(shown(settled(&Outcome::from(fell.clone()))), success());
    fell.down = vec![lemonfiber_core::model::Down {
        service: "jellyfin".to_owned(),
        name: "Jellyfin".to_owned(),
        how: lemonfiber_core::model::Fell::KeepsRestarting,
        said: Vec::new(),
        because: None,
    }];
    assert_eq!(
        shown(settled(&Outcome::from(fell))),
        shown(std::process::ExitCode::from(FAILURE))
    );
}

#[test]
fn a_start_that_left_running_a_part_it_could_not_check_still_exits_as_it_ran() {
    let mut unchecked = lifecycle(Some(0));
    unchecked.first.unchecked = vec![lemonfiber_core::model::Unchecked {
        service: "plex".to_owned(),
        adapter: "plex-adapter".to_owned(),
        why: "its adapter did not answer".into(),
    }];

    assert_eq!(shown(settled(&Outcome::from(unchecked))), success());
}

#[test]
fn an_apply_that_stopped_part_way_is_something_to_act_on_rather_than_a_success() {
    // Read back out of the progress file, `Applying` can only mean a previous run
    // died mid-write: what is written is written and what is not is not, and a
    // script that read success would go on against a machine that is in neither
    // state. Every other phase is the command doing what it was asked.
    let mut half_written = a_wizard();
    half_written.phase = Phase::Applying;
    assert_eq!(
        shown(settled(&Outcome::Wizard(half_written))),
        shown(std::process::ExitCode::from(VALIDATION))
    );

    for phase in [Phase::InProgress, Phase::Reviewing, Phase::Applied] {
        let mut standing = a_wizard();
        standing.phase = phase;
        assert_eq!(
            shown(settled(&Outcome::Wizard(standing))),
            success(),
            "{phase:?}"
        );
    }
}

#[test]
fn a_members_flag_and_the_household_languages_each_arrived() {
    let flagged = Outcome::SubtitleFlagged(lemonfiber_core::model::SubtitleFlagReport {
        id: "e2".to_owned(),
        language: "Dutch".to_owned(),
        flagged: lemonfiber_core::model::SubtitleFlagging::NonePlaced,
        rehearsed: false,
    });
    let named = Outcome::SubtitleLanguages(lemonfiber_core::model::SubtitleLanguagesReport {
        languages: Vec::new(),
    });
    assert_eq!(shown(settled(&flagged)), success());
    assert_eq!(shown(settled(&named)), success());
}

#[test]
fn a_rehearsal_ran_nothing_and_so_failed_at_nothing() {
    // A rehearsal carries no status because it spawned no process, which is the
    // one case where an absent status is not a run that was signalled. Reading it
    // as a failure would make `--dry-run` unusable from a script — the very thing
    // the flag exists for.
    let mut rehearsed = lifecycle(None);
    rehearsed.rehearsed = true;
    assert_eq!(shown(settled(&Outcome::from(rehearsed))), success());
}

#[test]
fn a_held_quality_choice_is_a_validation_result_rather_than_a_failure() {
    // Held means the operator has to say so explicitly, which is something they
    // can act on rather than something that went wrong.
    let held = QualityReport {
        rehearsed: false,
        choices: Vec::new(),
        music: None,
        customised: false,
        overwritten: None,
        offered: lemonfiber_core::model::QualityOffered::default(),
        sync: Vec::new(),
        changes: None,
        explained: None,
        disposition: Disposition::Held,
    };
    assert_ne!(format!("{:?}", settled(&Outcome::Quality(held))), success());
    let shown = QualityReport {
        rehearsed: false,
        choices: Vec::new(),
        music: None,
        customised: false,
        overwritten: None,
        offered: lemonfiber_core::model::QualityOffered::default(),
        sync: Vec::new(),
        changes: None,
        explained: None,
        disposition: Disposition::Shown,
    };
    assert_eq!(
        format!("{:?}", settled(&Outcome::Quality(shown))),
        success()
    );
}

#[test]
fn a_sync_that_could_not_write_a_curator_is_a_failure() {
    use lemonfiber_core::model::{Proof, ProofState, QualitySync, SyncApplied, SyncState};
    let syncing = |applied: SyncApplied, disposition| {
        Outcome::Quality(QualityReport {
            sync: vec![QualitySync {
                curator: "Sonarr".to_owned(),
                media_type: "tv".to_owned(),
                state: SyncState::Drift,
                diff: lemonfiber_core::model::SyncDiff::default(),
                differences: Vec::new(),
                proof: Proof {
                    state: ProofState::Unproven,
                    checked: None,
                    against: "Sonarr".to_owned(),
                    why: None,
                },
                applied: Some(applied),
            }],
            disposition,
            ..QualityReport::default()
        })
    };
    let refused = || SyncApplied::Refused {
        why: "down".to_owned(),
    };
    for disposition in [Disposition::Synced, Disposition::WouldSync] {
        assert_ne!(
            format!("{:?}", settled(&syncing(refused(), disposition))),
            success()
        );
        assert_eq!(
            format!("{:?}", settled(&syncing(SyncApplied::Written, disposition))),
            success()
        );
    }
}

#[test]
fn an_upgrade_that_no_service_started_is_not_a_success() {
    let started = UpgradeReport {
        rehearsed: false,
        confirmed: true,
        media: vec![UpgradeMedia {
            media_type: "tv".to_owned(),
            preset: "Balanced".to_owned(),
            total: lemonfiber_core::model::Total::Bytes(3_000_000_000),
            outcome: Some(Triggered::Started),
        }],
    };
    assert_eq!(
        format!("{:?}", settled(&Outcome::Upgrade(started))),
        success()
    );
    let refused = UpgradeReport {
        rehearsed: false,
        confirmed: true,
        media: vec![UpgradeMedia {
            media_type: "tv".to_owned(),
            preset: "Balanced".to_owned(),
            total: lemonfiber_core::model::Total::Bytes(3_000_000_000),
            outcome: Some(Triggered::Failed {
                detail: "boom".to_owned(),
            }),
        }],
    };
    assert_ne!(
        format!("{:?}", settled(&Outcome::Upgrade(refused))),
        success()
    );
}

/// A removal that would take somebody, as it stands before it is confirmed.
fn removal(revoked: lemonfiber_core::model::Revoked) -> lemonfiber_core::model::HouseholdRemoval {
    lemonfiber_core::model::HouseholdRemoval {
        rehearsed: false,
        name: "ana".to_owned(),
        confirmed: !matches!(revoked, Revoked::Nothing),
        offer: "00000000-00000000-00000000".to_owned(),
        requests: 1,
        asks_through_the_request_service: true,
        revoked,
        watch_history: "Their watch history goes with the account, and cannot be got back."
            .to_owned(),
        own_account: None,
        taken_out: lemonfiber_core::ports::service::TakenOut::NotKnown,
        findings: Vec::new(),
    }
}

#[test]
fn a_device_let_in_or_rehearsed_succeeds_and_one_left_out_fails() {
    use lemonfiber_core::model::ApprovalReport;
    let approved = |approved, rehearsed| {
        shown(settled(&Outcome::Approved(ApprovalReport {
            approved,
            rehearsed,
        })))
    };
    assert_eq!(approved(true, false), success());
    assert_eq!(approved(false, true), success());
    assert_ne!(approved(false, false), success());
}

#[test]
fn the_key_to_subscribe_with_or_what_a_wake_said_succeeds_once_it_arrives() {
    use lemonfiber_core::push::{PushKey, Wake};
    let key = PushKey {
        public_key: "BAkey".to_owned(),
    };
    let wake = Wake {
        id: "the-wake".to_owned(),
        title: "lemonfiber".to_owned(),
        says: "Sonarr stopped answering".to_owned(),
        sent: lemonfiber_core::instant::Instant::EPOCH,
    };
    assert_eq!(shown(settled(&Outcome::PushKey(key))), success());
    assert_eq!(shown(settled(&Outcome::Wake(wake))), success());
}

mod changes;
mod plugins;
mod questions;
mod rewiring;
mod unclaimed;
mod unsettled;

#[test]
fn the_device_keys_listed_and_metadata_imported_each_arrived() {
    let imported = Outcome::DeviceKeyMetadata(lemonfiber_core::device_keys::Imported {
        serial: 92,
        next_update: lemonfiber_core::instant::Instant::from_seconds(1_794_009_600),
        imported: lemonfiber_core::instant::Instant::from_seconds(1_791_849_600),
        revoked: vec!["yubikey".to_owned()],
        rehearsed: true,
    });
    let listed = Outcome::DeviceKeys(lemonfiber_core::device_keys::Listing {
        keys: Vec::new(),
        revoked: None,
        rehearsed: false,
        metadata: None,
    });
    assert_eq!(shown(settled(&imported)), success());
    assert_eq!(shown(settled(&listed)), success());
}

#[test]
fn a_pass_reload_or_replay_left_unasked_or_undecided_fails_and_any_other_arrives() {
    use crate::render::fixtures::{announcing, crossing};
    use lemonfiber_core::model::{
        AnnounceState, AutomationsReport, CrossSeedReport, CrossSeedState, Reloaded, Replayed,
        Searched,
    };
    let why = || "it cannot be asked".to_owned();
    let searched = |searched| CrossSeedReport {
        searched: Some(searched),
        ..crossing(CrossSeedState::Ready)
    };
    let failed = [
        Outcome::CrossSeed(searched(Searched::Unanswered { why: why() })),
        Outcome::Announce(lemonfiber_core::model::AnnounceReport {
            reloaded: Some(Reloaded::Unanswered { why: why() }),
            ..announcing(AnnounceState::Ready)
        }),
        Outcome::Announce(lemonfiber_core::model::AnnounceReport {
            replayed: Some(Replayed::Unanswered { why: why() }),
            ..announcing(AnnounceState::Ready)
        }),
        Outcome::Announce(lemonfiber_core::model::AnnounceReport {
            replayed: Some(Replayed::Unsupported { why: why() }),
            ..announcing(AnnounceState::Ready)
        }),
    ];
    let arrived = [
        Outcome::CrossSeed(searched(Searched::Started)),
        Outcome::CrossSeed(searched(Searched::Busy)),
        Outcome::Announce(lemonfiber_core::model::AnnounceReport {
            reloaded: Some(Reloaded::Loaded { filters: 1 }),
            replayed: Some(Replayed::Unparsed),
            ..announcing(AnnounceState::Ready)
        }),
        Outcome::Automations(AutomationsReport::default()),
        Outcome::ViewingHistory(lemonfiber_core::model::ViewingHistoryReport {
            state: lemonfiber_core::model::HistoryState::Off,
            begins: None,
            plays: Vec::new(),
            rehearsed: false,
        }),
    ];

    for outcome in &failed {
        assert_ne!(shown(settled(outcome)), success(), "{outcome:?}");
    }
    for outcome in &arrived {
        assert_eq!(shown(settled(outcome)), success(), "{outcome:?}");
    }
}

#[test]
fn only_a_plugin_read_is_judged_as_one() {
    let unrelated = || Outcome::Automations(lemonfiber_core::model::AutomationsReport::default());
    assert_eq!(shown(super::plugin_checked(&unrelated())), success());
    assert_eq!(shown(super::plugin_proved(&unrelated())), success());
}

#[test]
fn only_a_migration_is_judged_as_one() {
    assert_eq!(
        shown(super::migrated(&Outcome::Automations(
            lemonfiber_core::model::AutomationsReport::default()
        ))),
        success()
    );
}

#[test]
fn the_metrics_pipeline_succeeds_only_where_it_is_healthy_or_nothing_declares_an_exporter() {
    use lemonfiber_core::model::{MetricsReport, MetricsState};
    let report = |state| {
        Outcome::Metrics(MetricsReport {
            state,
            proof: lemonfiber_core::model::Proof {
                state: lemonfiber_core::model::ProofState::Unproven,
                checked: None,
                against: "the store".to_owned(),
                why: None,
            },
            hosted: true,
            targets: Vec::new(),
            dashboards: Vec::new(),
            renderer: None,
            keep_days: 30,
            bytes: 0,
            projected_bytes: 0,
            rehearsed: false,
            unaddressed: None,
        })
    };
    for state in [MetricsState::Healthy, MetricsState::Unconfigured] {
        assert_eq!(shown(settled(&report(state))), success(), "{state:?}");
    }
    for state in [
        MetricsState::Partial,
        MetricsState::Stale,
        MetricsState::UnconfiguredStore,
    ] {
        assert_ne!(shown(settled(&report(state))), success(), "{state:?}");
    }
}

#[test]
fn a_cleanup_answer_succeeds_whatever_it_says_of_the_library() {
    use lemonfiber_core::model::{CleanupReport, CleanupState, Proof, ProofState};
    for state in [CleanupState::Degraded, CleanupState::AwaitingConfirmation] {
        let answered = Outcome::Cleanup(Box::new(CleanupReport {
            state,
            proof: Proof {
                state: ProofState::Unknown,
                checked: None,
                against: "the record of playback".to_owned(),
                why: None,
            },
            idle_days: 180,
            refused: None,
            plan: None,
            nothing_matches: true,
            applied: None,
            rehearsed: false,
        }));
        assert_eq!(shown(settled(&answered)), success(), "{state:?}");
    }
}

#[test]
fn what_made_no_room_is_no_failure() {
    let other = Outcome::Password(lemonfiber_core::app::password::PasswordReport {
        device_keys_revoked: false,
    });
    assert_eq!(super::making_room(&other), std::process::ExitCode::SUCCESS);
}

#[test]
fn a_start_that_left_a_service_out_is_no_success() {
    use lemonfiber_core::model::{LeftOut, Wanted};
    let came_to = |report: LifecycleReport| shown(settled(&Outcome::from(report)));
    assert_eq!(
        came_to(lifecycle(Some(0))),
        shown(std::process::ExitCode::SUCCESS)
    );

    let mut report = lifecycle(Some(0));
    report.carried_over.left_out = vec![LeftOut {
        service: "books".to_owned(),
        runs_on: true,
        wants: Wanted::Service {
            service: "gluetun".to_owned(),
        },
    }];

    assert_eq!(
        came_to(report),
        shown(std::process::ExitCode::from(FAILURE))
    );
}
