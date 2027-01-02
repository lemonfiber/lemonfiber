//! A change exits on whether it happened, and on what it left behind.

use super::*;
use lemonfiber_core::instant::Instant;

/// A walk that ended in one state, with nothing else to say about it.
fn walked(state: WalkState) -> Outcome {
    Outcome::Walkthrough(WalkthroughReport {
        shape: Shape::Pipeline,
        state,
        proves: String::new(),
        item: None,
        lines: Vec::new(),
        stopped: None,
        link: None,
        handover: None,
        suggestions: Vec::new(),
        in_background: false,
        already_here: false,
    })
}

#[test]
fn a_restore_that_overwrote_nothing_is_not_reported_as_a_restore() {
    // The listing is what a run that has not been confirmed produces, and a
    // script told it succeeded would believe the archive had been put back.
    use lemonfiber_core::app::restore::{Preview, Report as Restored, Restoration};
    use lemonfiber_core::backup::{Manifest, SCHEMA, Scope};

    let would = Preview {
        manifest: Manifest {
            schema: SCHEMA,
            product_version: "0.7.0".to_owned(),
            created_at: Instant::from_seconds(1_785_369_600),
            data_root: "/srv/media".to_owned(),
            scope: Scope::WholeStack,
            sensitive: true,
            members: Vec::new(),
        },
        downgrade: false,
        relocation: None,
        agreement: "5c3a1d20".to_owned(),
    };
    assert_eq!(
        shown(settled(&Outcome::Restore(Restoration {
            rehearsed: false,
            would: would.clone(),
            data_location: None,
            done: None,
        }))),
        shown(std::process::ExitCode::from(VALIDATION))
    );
    assert_eq!(
        shown(settled(&Outcome::Restore(Restoration {
            rehearsed: false,
            would,
            data_location: None,
            done: Some(Restored {
                scope: Scope::WholeStack,
                from_version: "0.7.0".to_owned(),
                relocated: None,
                set_aside: Vec::new(),
            }),
        }))),
        success()
    );
}

#[test]
fn a_capture_and_a_bundle_succeed_by_having_arrived() {
    use lemonfiber_core::app::support::Bundle;
    use lemonfiber_core::backup::Scope;
    use lemonfiber_core::backup::run::Report as Capture;
    use lemonfiber_core::bundle::Contents;

    assert_eq!(
        shown(settled(&Outcome::Backup(Capture {
            path: std::path::PathBuf::from("/data/lemonfiber/backups/full.tar.gz"),
            scope: Scope::WholeStack,
            sensitive: true,
            missing: Vec::new(),
            pruned: Vec::new(),
            pace: lemonfiber_core::backup::Pace::of(1_024),
            rehearsed: false,
        }))),
        success()
    );
    assert_eq!(
        shown(settled(&Outcome::Bundle(Bundle {
            rehearsed: false,
            contents: Contents::default(),
            bytes: 0,
            path: None,
            would_go: None,
        }))),
        success()
    );
}

/// A run that halted part-way left the stack on two versions at once, which is
/// exactly the case a script must not read as done.
#[test]
fn only_an_update_that_stopped_part_way_is_a_failure() {
    use lemonfiber_core::update::State;

    let moving = |state| moved(state, None, lemonfiber_core::model::FirstStart::default());

    assert_eq!(moving(State::Current), success());
    assert_eq!(moving(State::UpdatesAvailable), success());
    assert_eq!(moving(State::Updated), success());
    let halted = shown(std::process::ExitCode::from(FAILURE));
    assert_eq!(moving(State::Partial), halted);
    assert_eq!(moving(State::Failed), halted);
}

/// A run that moved everything and could not start the stack again.
///
/// `Updated` is the truth about the update and success is not the truth about
/// the machine: most of the stack came down for the capture and is still down,
/// so a script that read success here would go on against services that are not
/// answering.
#[test]
fn an_update_that_worked_and_left_the_stack_down_is_not_a_success() {
    use lemonfiber_core::update::State;

    let left_down = |state| {
        moved(
            state,
            Some("the stack would not start again — lemonfiber up"),
            lemonfiber_core::model::FirstStart::default(),
        )
    };

    for state in [State::Updated, State::UpdatesAvailable] {
        assert_eq!(
            left_down(state),
            shown(std::process::ExitCode::from(FAILURE)),
            "{state:?}"
        );
    }
}

/// A run that moved every service and brought back a part it could not claim exits as
/// that refusal, the part stopped again; one that moved only part of the way, or could not
/// stop that part again, fails whatever else it left.
#[test]
fn an_update_that_left_a_part_unclaimed_exits_as_the_refusal_unless_it_failed() {
    use lemonfiber_core::update::State;

    let unclaimed = vec![lemonfiber_core::model::Unclaimed {
        service: "trackarr".to_owned(),
        adapter: Some("trackarr-adapter".to_owned()),
        why: "trackarr was claimed and answers that anybody may still take it"
            .to_owned()
            .into(),
    }];
    let left = lemonfiber_core::model::FirstStart {
        unclaimed: unclaimed.clone(),
        ..lemonfiber_core::model::FirstStart::default()
    };
    let running = lemonfiber_core::model::FirstStart {
        unclaimed,
        unstopped: vec![lemonfiber_core::model::Unstopped {
            service: "trackarr".to_owned(),
            because: "the engine is gone".to_owned(),
        }],
        ..lemonfiber_core::model::FirstStart::default()
    };
    let refusal = lemonfiber_error::codes::leaves(lemonfiber_error::codes::life::UNCLAIMED_STOPPED);
    let failed = shown(std::process::ExitCode::from(FAILURE));

    let refused = moved(
        State::Updated,
        Some("sonarr did not come back"),
        left.clone(),
    );
    assert_eq!(refused, shown(std::process::ExitCode::from(refusal.exit())));
    assert_eq!(moved(State::Partial, None, left.clone()), failed);
    assert_eq!(moved(State::Updated, None, running), failed);
    let proof_unstopped = vec![lemonfiber_core::model::Unstopped {
        service: "sonarr".to_owned(),
        because: "a proof it owed did not hold, and it would not stop".to_owned(),
    }];
    let proved = lemonfiber_core::model::FirstStart {
        unstopped: proof_unstopped.clone(),
        ..left
    };
    assert_eq!(
        moved(State::Updated, None, proved),
        shown(std::process::ExitCode::from(refusal.exit()))
    );
    let only_proved = lemonfiber_core::model::FirstStart {
        unstopped: proof_unstopped,
        ..lemonfiber_core::model::FirstStart::default()
    };
    assert_eq!(moved(State::Updated, None, only_proved), failed);
}

/// What an update run that ended `state`, with `halted`, having first started `first`,
/// exits on.
fn moved(
    state: lemonfiber_core::update::State,
    halted: Option<&str>,
    first: lemonfiber_core::model::FirstStart,
) -> String {
    let run = a_run(state, (halted, first), Vec::new());
    shown(settled(&Outcome::from(run)))
}

/// An update run that ended `state`, with `halted`, having first started `first` and left each
/// step of `unsettled`.
pub(super) fn a_run(
    state: lemonfiber_core::update::State,
    (halted, first): (Option<&str>, lemonfiber_core::model::FirstStart),
    unsettled: Vec<lemonfiber_core::model::Unsettled>,
) -> lemonfiber_core::update::run::Report {
    lemonfiber_core::update::run::Report {
        rehearsed: false,
        state,
        changes: Vec::new(),
        in_flight: Vec::new(),
        in_flight_unread: Vec::new(),
        interrupted: Vec::new(),
        interrupted_unread: Vec::new(),
        interrupts: Vec::new(),
        proxy: None,
        backs_up: false,
        confirmed: true,
        backup: None,
        stack_edits: Vec::new(),
        applied: Vec::new(),
        halted: halted.map(str::to_owned),
        held: Vec::new(),
        stayed_down: Vec::new(),
        left_stopped: Vec::new(),
        changelog: lemonfiber_core::changelog::Notes::unread(),
        offer: String::new(),
        unvetted: None,
        moved: Vec::new(),
        moves: Vec::new(),
        guards: Vec::new(),
        unsettled,
        watched: None,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
        pulled_into: None,
        first,
    }
}

#[test]
fn only_a_walk_that_stopped_is_a_failure() {
    // One that finished worked; one still downloading is working, and calling
    // that a failure would contradict the sentence that has just told the
    // operator nothing was cancelled; and one that found the content already
    // here answered the question it was asked.
    assert_eq!(shown(settled(&walked(WalkState::Complete))), success());
    assert_eq!(shown(settled(&walked(WalkState::Downloading))), success());
    assert_eq!(shown(settled(&walked(WalkState::Skipped))), success());
    assert_ne!(shown(settled(&walked(WalkState::Failed))), success());
}

#[test]
fn a_guard_that_ended_is_a_report_rather_than_a_failure() {
    // It ended because the data location went, which is what it was watching
    // for, and it says whether it got the services stopped.
    let stranded = Outcome::Watch(lemonfiber_core::model::SupervisionReport {
        rehearsed: false,
        forms: vec!["library".to_owned()],
        reason: "the data location is no longer present".to_owned(),
        stopped: false,
        services: Vec::new(),
        unstopped: Vec::new(),
        outside: Vec::new(),
        would: None,
    });
    assert_eq!(shown(settled(&stranded)), success());
}

/// A removal carrying nothing, so a case about its state is about its state.
fn a_removal(
    removal: lemonfiber_core::uninstall::Removal,
) -> lemonfiber_core::uninstall::Uninstall {
    lemonfiber_core::uninstall::Uninstall {
        rehearsed: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
        manifest: lemonfiber_core::uninstall::Manifest {
            tier: lemonfiber_core::uninstall::Tier::Stop,
            removes: String::new(),
            keeps: String::new(),
            items: Vec::new(),
            bytes: 0,
            foreign: Vec::new(),
            volume: None,
            coming: Vec::new(),
            coming_unread: Vec::new(),
            outside: Vec::new(),
            backup: None,
            backups: None,
            confidence: lemonfiber_core::uninstall::Confidence::whole(),
            agreement: String::new(),
        },
        removal,
        still_going: Vec::new(),
    }
}

/// A reading and a rehearsal both succeed: neither was asked to remove anything,
/// so neither has failed to. A removal that ran and left something behind is the
/// one answer a script must not read as done.
#[test]
fn only_a_removal_that_left_something_behind_earns_a_failure() {
    use lemonfiber_core::uninstall::{Left, Removal};

    let code = |removal| super::super::settled(&Outcome::Uninstall(a_removal(removal)));

    assert_eq!(code(Removal::Surveyed), std::process::ExitCode::SUCCESS);
    assert_eq!(code(Removal::Confirmed), std::process::ExitCode::SUCCESS);
    assert_eq!(
        code(Removal::Complete {
            gone: vec!["/srv/media".to_owned()],
            credentials: Vec::new(),
            not_backed_up: false,
            backups: None,
        }),
        std::process::ExitCode::SUCCESS
    );
    assert_eq!(
        code(Removal::Partial {
            gone: Vec::new(),
            credentials: Vec::new(),
            not_backed_up: false,
            backups: None,
            left: vec![Left {
                name: "/srv/media".to_owned(),
                why: "permission denied".to_owned(),
                by_hand: "rm -rf '/srv/media'".to_owned(),
            }],
        }),
        std::process::ExitCode::from(super::super::FAILURE)
    );
}

/// A record still on the old stack and not on the new is the operator's to look at.
#[test]
fn an_import_that_left_a_record_behind_is_not_a_success() {
    let partial = lemonfiber_core::model::ImportReport {
        stance: Stance::Applied,
        not_carried: vec![lemonfiber_core::model::UnsupportedReport {
            what: "Bake Off".to_owned(),
            because: "no such profile here".to_owned(),
        }],
        ..lemonfiber_core::model::ImportReport::default()
    };
    assert_eq!(
        settled(&Outcome::Import(partial)),
        std::process::ExitCode::from(super::super::VALIDATION)
    );
    let whole = lemonfiber_core::model::ImportReport {
        stance: Stance::Applied,
        ..lemonfiber_core::model::ImportReport::default()
    };
    assert_eq!(
        settled(&Outcome::Import(whole)),
        std::process::ExitCode::SUCCESS
    );
}

/// A stack left half up is the operator's to finish, not a success.
#[test]
fn a_replacement_that_left_something_running_is_not_a_success() {
    let partial = lemonfiber_core::model::ReplaceReport {
        stance: Stance::Applied,
        still_running: vec!["radarr".to_owned()],
        ..lemonfiber_core::model::ReplaceReport::default()
    };
    assert_eq!(
        settled(&Outcome::Replacement(partial)),
        std::process::ExitCode::from(super::super::VALIDATION)
    );
    let whole = lemonfiber_core::model::ReplaceReport {
        stance: Stance::Applied,
        ..lemonfiber_core::model::ReplaceReport::default()
    };
    assert_eq!(
        settled(&Outcome::Replacement(whole)),
        std::process::ExitCode::SUCCESS
    );
}

/// The same for standing beside: nowhere left to listen is something the operator
/// resolves, not a run that fell over.
#[test]
fn standing_beside_exits_on_whether_it_could() {
    let refused = lemonfiber_core::model::BesideReport {
        refusal: Some("nowhere left to listen".to_owned()),
        ..lemonfiber_core::model::BesideReport::default()
    };
    assert_eq!(
        settled(&Outcome::Beside(refused)),
        std::process::ExitCode::from(super::super::VALIDATION)
    );
    let stood = lemonfiber_core::model::BesideReport {
        stance: Stance::Applied,
        ..lemonfiber_core::model::BesideReport::default()
    };
    assert_eq!(
        settled(&Outcome::Beside(stood)),
        std::process::ExitCode::SUCCESS
    );
}

/// A refusal is something the operator has to resolve, and a script needs to tell
/// that from a run that merely failed.
#[test]
fn a_refused_adoption_exits_on_what_the_operator_must_resolve() {
    let refused = lemonfiber_core::model::AdoptReport {
        refusal: Some("a database a later version wrote".to_owned()),
        ..lemonfiber_core::model::AdoptReport::default()
    };
    assert_eq!(
        settled(&Outcome::Adoption(refused)),
        std::process::ExitCode::from(super::super::VALIDATION)
    );
}

#[test]
fn adopting_and_rehearsing_it_both_exit_successfully() {
    let adopted = lemonfiber_core::model::AdoptReport {
        stance: Stance::Applied,
        ..lemonfiber_core::model::AdoptReport::default()
    };
    assert_eq!(
        settled(&Outcome::Adoption(adopted)),
        std::process::ExitCode::SUCCESS
    );
    let rehearsed = lemonfiber_core::model::AdoptReport {
        stance: Stance::Pending,
        ..lemonfiber_core::model::AdoptReport::default()
    };
    assert_eq!(
        settled(&Outcome::Adoption(rehearsed)),
        std::process::ExitCode::SUCCESS
    );
}

#[test]
fn a_pause_a_client_did_not_take_is_not_reported_as_a_pause() {
    use lemonfiber_core::bandwidth::{Paused, Pauses, Pausing, Pulling};
    let report = |now: Option<Pulling>, rehearsed: bool| {
        Outcome::Pausing(Pauses {
            asked: Pausing::Pause,
            clients: vec![Paused {
                client: "qbittorrent".to_owned(),
                was: Some(Pulling::Fetching),
                now,
                unreached: None,
            }],
            caution: None,
            rehearsed,
            offer: String::new(),
        })
    };
    let succeeded = std::process::ExitCode::SUCCESS;
    assert_eq!(settled(&report(Some(Pulling::Stopped), false)), succeeded);
    assert_ne!(settled(&report(Some(Pulling::Fetching), false)), succeeded);
    assert_ne!(settled(&report(None, false)), succeeded);
    assert_eq!(settled(&report(None, true)), succeeded);
}
