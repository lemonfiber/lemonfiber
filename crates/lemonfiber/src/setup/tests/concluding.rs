//! How a run of setup says it ended, to a script and to a person.

use lemonfiber_core::config::{Protocols, Settings};

use super::super::{concluded, document, Background, SetupOutcome};

/// A script that ran setup non-interactively is told what it configured — and
/// deliberately not told anything that could be a credential, because a report
/// a script can read is one a script can log.
#[test]
fn a_setup_a_script_asked_for_is_one_document_it_can_parse() {
    let settings = Settings {
        protocols: Protocols::both(),
        data_root: Some(std::path::PathBuf::from("/srv/media")),
        service_user: Some((1000, 1000)),
        ..Settings::default()
    };

    let said = document(SetupOutcome::Applied, &settings, kept_watch()).text();

    assert_eq!(said.lines().count(), 1, "one document: {said}");
    assert!(said.contains("\"kind\":\"setup\""), "{said}");
    assert!(said.contains("\"outcome\":\"applied\""), "{said}");
    assert!(
        said.contains("/srv/media"),
        "and what it settled on: {said}"
    );
    assert!(said.contains("\"1000:1000\""), "{said}");
    assert!(said.contains("\"name\":\"watch\""), "{said}");
    assert!(said.contains("\"read_as_no\":[\"--autostart\"]"), "{said}");
}

/// A machine that keeps watch, where the other flag was not given.
fn kept_watch() -> Background {
    Background {
        jobs: vec![lemonfiber_core::model::BackgroundJob {
            name: "watch".to_owned(),
            wanted: true,
            standing: lemonfiber_core::model::Hosting::Hosted,
            why: None,
            lacking: None,
            command: "lemonfiber hosting install watch".to_owned(),
        }],
        read_as_no: vec!["--autostart".to_owned()],
    }
}

/// A machine that was already set up ends a different way and answers in the
/// same shape, which is the whole reason one place decides it.
#[test]
fn a_run_that_asked_nothing_still_says_how_it_ended() {
    let said = document(
        SetupOutcome::AlreadySetUp,
        &Settings::default(),
        Background::default(),
    )
    .text();

    assert!(said.contains("\"outcome\":\"already-set-up\""), "{said}");
    assert!(
        !said.contains("password") && !said.contains("key"),
        "and nothing that could be a credential: {said}"
    );
}

/// Both audiences, so neither branch is one nothing runs.
#[test]
fn both_audiences_a_conclusion_is_written_for_are_reachable() {
    let prose = ["it ended".to_owned()];
    for parsed in [false, true] {
        concluded(
            SetupOutcome::Abandoned,
            &Settings::default(),
            Background::default(),
            &prose,
            parsed,
        );
    }
}
