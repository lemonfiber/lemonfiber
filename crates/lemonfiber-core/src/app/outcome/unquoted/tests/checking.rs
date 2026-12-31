//! What checking the stack, wiring it, walking through it and recording a plugin quote of a
//! service.

use lemonfiber_fixtures::passwords::a_password;

use super::changing::assert_operators;
use super::{told, why};
use crate::app::Outcome;
use crate::doctor::{Category, Finding, Overall, Verdict};
use crate::error::{Problem, Remedy};
use crate::model::{AdministratorReset, DoctorReport, OncePassword, Unclaimed, WalkthroughReport};
use crate::plugin::{Changed, Failed, Installs, Recorded, Verification};
use crate::walkthrough::{Reason as Stopping, Shape, State, Stopped};

/// A problem quoting a line, beneath which another quotes one too.
fn problem() -> Problem {
    let quoting = || {
        let code = crate::error::codes::host::SCHEDULED_RUN_FAILED;
        Problem::new(
            code,
            "it did not start",
            "Nothing runs.",
            Remedy::new("Start it"),
        )
        .quoting(["a line it wrote".to_owned()])
    };
    quoting().caused_by(quoting())
}

/// A finding about a service, come to `verdict`, with a line it said for itself.
fn finding(verdict: Verdict) -> Finding {
    let mut found = Finding::in_category(Category::Services, "services.server", "It", verdict);
    found.said = Some("a line it wrote".to_owned());
    found
}

/// **A diagnosis quotes a service's lines to the operator alone**, in what a service said for
/// itself and in the problem of each finding, whichever check raised it.
#[test]
fn a_diagnosis_reaches_a_key_without_the_lines_its_problems_quote() {
    let report = DoctorReport {
        overall: Overall::Broken,
        findings: vec![
            finding(Verdict::Warn(problem())),
            finding(Verdict::Fail(problem())),
            finding(Verdict::Pass { note: None }),
        ],
        rehearsed: false,
    };

    let outcome = Outcome::Doctor(report);
    assert_operators(&outcome, 7);
    let Outcome::Doctor(keyed) = outcome.for_a_key() else {
        unreachable!("a diagnosis stays one");
    };
    assert!(keyed.findings.iter().take(2).all(
        |one| matches!(&one.verdict, Verdict::Warn(kept) | Verdict::Fail(kept)
            if kept.summary == "it did not start")
    ));
}

/// **What the checks made of an install quotes a service's lines to the operator alone**, as
/// they read now and as they read before.
#[test]
fn what_the_checks_made_of_an_install_reaches_a_key_without_the_lines_it_quotes() {
    let changed = || Changed {
        now: finding(Verdict::Fail(problem())),
        before: Some(Verdict::Warn(problem())),
    };
    let mut install = super::changing::an_install();
    (install.proofs, install.reversed) = (Vec::new(), None);
    install.verified = Some(Verification {
        broke: vec![changed()],
        unsettled: vec![changed()],
    });

    let installs = Installs {
        install: Some(Box::new(install)),
        ..Installs::default()
    };
    assert_operators(&Outcome::Plugins(installs), 10);
}

/// **A seed carries why it stopped a part with none of its lines** to anybody but the operator.
#[test]
fn a_seed_carries_why_a_part_was_stopped_to_a_key_without_its_lines() {
    let seeded = Outcome::Seed(crate::seed::Report {
        stopped: vec![Unclaimed {
            service: "server".to_owned(),
            adapter: None,
            why: why(),
        }],
        ..crate::seed::Report::default()
    });
    let carried = |outcome: Outcome| {
        let Outcome::Seed(report) = outcome else {
            unreachable!("a seed stays one");
        };
        let whys = report.stopped.into_iter().map(|one| one.why);
        whys.map(|one| (one.why(), one.lines().len()))
            .collect::<Vec<_>>()
    };
    let because = "it did not become healthy".to_owned();

    assert_eq!(carried(seeded.clone()), [(because.clone(), 1)]);
    assert_eq!(carried(seeded.for_a_key()), [(because, 0)]);
}

/// **A walk that stopped says what the services were saying to the operator alone.**
#[test]
fn a_walk_that_stopped_reaches_a_key_without_what_the_services_were_saying() {
    let lines = vec!["a line it wrote".to_owned()];
    let walked = WalkthroughReport {
        shape: Shape::Pipeline,
        state: State::Searching,
        proves: String::new(),
        item: None,
        lines: Vec::new(),
        stopped: Some(Stopped::quoting(Stopping::Stalled, lines)),
        link: None,
        handover: None,
        suggestions: Vec::new(),
        in_background: false,
        already_here: false,
    };

    assert_operators(&Outcome::Walkthrough(walked), 1);
}

/// **A recording that failed quotes its container to the operator alone.**
#[test]
fn a_recording_that_failed_reaches_a_key_without_what_its_container_wrote() {
    let recorded = Recorded {
        id: "reader".to_owned(),
        refusals: Vec::new(),
        recordings: Vec::new(),
        failed: vec![Failed {
            service: "reader".to_owned(),
            step: "starting it".to_owned(),
            why: "it exited".to_owned(),
            log: vec!["a line it wrote".to_owned()],
            asked: Vec::new(),
        }],
        holds: false,
    };

    assert_operators(&Outcome::PluginRecording(recorded), 1);
}

/// **The password a reset gave an administrator is shown to the operator alone.**
#[test]
fn a_reset_of_an_administrator_reaches_a_key_without_the_password_it_set() {
    let password = a_password();
    let reset = Outcome::AdministratorReset(AdministratorReset {
        name: "Sam".to_owned(),
        password: Some(OncePassword::shown(&password)),
        restored: true,
        signed_out: Vec::new(),
        rehearsed: false,
    });

    let [key, member, operator] = told(&reset);

    assert!(operator.contains(&password));
    for theirs in [key, member] {
        assert!(theirs.contains("Sam"));
        assert!(!theirs.contains(&password));
    }
}
