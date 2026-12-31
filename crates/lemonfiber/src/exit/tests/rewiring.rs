//! A change to what fills a capability or to a setting exits on what it brought up again.

use super::*;

/// A substitution that was worked out is an answer, whether or not it was written; one
/// that left a part unrun or a service not come up fails.
#[test]
fn a_substitution_exits_successfully_unless_something_it_brought_up_did_not_come_up() {
    let made = |applied, unran: Vec<lemonfiber_core::model::Unran>| {
        Outcome::Substitution(lemonfiber_core::model::SubstitutionReport {
            rehearsed: false,
            ended: Vec::new(),
            unvetted: None,
            created_again: Vec::new(),
            restarts: Vec::new(),
            unran,
            substitution: lemonfiber_core::wiring::Substitution {
                capability: "indexer.search".to_owned(),
                was: Some("prowlarr".to_owned()),
                now: "nzbhydra2".to_owned(),
                asked_by: vec!["bindery".to_owned()],
                along: Vec::new(),
                leaves_unfilled: Vec::new(),
                leaves_behind: Vec::new(),
                stops: Vec::new(),
                starts: Vec::new(),
                stops_called: Vec::new(),
                starts_called: Vec::new(),
                setting: "indexer.search=nzbhydra2".to_owned(),
                why: None,
            },
            agreement: "1a2b3c4d-5e6f7a8b-9c0d1e2f".to_owned(),
            applied,
            guards: Vec::new(),
            signing_in: None,
            unsettled: Vec::new(),
            watched: None,
        })
    };
    let stops = |applied| match made(applied, Vec::new()) {
        Outcome::Substitution(mut report) => {
            report.substitution.stops = vec!["prowlarr".to_owned()];
            report.restarts = vec!["gluetun".to_owned()];
            crate::engine::stopped_by(&Outcome::Substitution(report))
        }
        _ => Vec::new(),
    };
    assert_eq!(
        stops(false),
        ["prowlarr", "gluetun"],
        "a choice only read names what it stops and what it starts again"
    );
    assert!(stops(true).is_empty(), "one carried out stops nothing more");
    assert_eq!(
        settled(&made(true, Vec::new())),
        std::process::ExitCode::SUCCESS
    );
    assert_eq!(
        settled(&made(false, Vec::new())),
        std::process::ExitCode::SUCCESS
    );
    let unrisen = vec![lemonfiber_core::model::Unran {
        service: "bindery".to_owned(),
        because: "it did not become healthy within 120 seconds"
            .to_owned()
            .into(),
    }];
    assert_eq!(
        settled(&made(true, unrisen)),
        std::process::ExitCode::from(FAILURE)
    );
}

#[test]
fn a_setting_changed_and_left_unrestarted_is_a_failure_and_a_reading_that_says_so_is_not() {
    let report = |unrestarted: Option<&str>, applied: bool| {
        Outcome::Settings(lemonfiber_core::model::SettingsReport {
            settings: Vec::new(),
            secrets: Vec::new(),
            change: Some(lemonfiber_core::model::SettingChange {
                settings: vec![lemonfiber_core::model::SettingMove {
                    setting: "gluetun:countries".to_owned(),
                    was: None,
                    value: Some("Belgium".to_owned()),
                    consequence: None,
                    default: lemonfiber_core::model::SettingDefault::Declared {
                        value: "wireguard".to_owned(),
                    },
                }],
                regenerates: vec!["gluetun".to_owned()],
                restarts: vec!["gluetun".to_owned()],
                applied,
                agreement: String::new(),
                unrestarted: unrestarted.map(Into::into),
                proved: Vec::new(),
                stopped: Vec::new(),
                unstopped: Vec::new(),
                unchecked: Vec::new(),
                unasked: None,
                waiting: Vec::new(),
                starts: Vec::new(),
                deferred: Vec::new(),
                claimed: Vec::new(),
            }),
            entered: None,
            rehearsed: false,
            unvetted: None,
            waiting: Vec::new(),
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
        })
    };
    assert_eq!(
        shown(settled(&report(None, true))),
        shown(std::process::ExitCode::SUCCESS)
    );
    assert_eq!(
        shown(settled(&report(Some("the engine is not running"), true))),
        shown(std::process::ExitCode::from(FAILURE))
    );
    assert_eq!(
        shown(settled(&report(Some("what runs could not be read"), false))),
        shown(std::process::ExitCode::SUCCESS)
    );
}

#[test]
fn a_secret_entered_and_left_unrestarted_is_a_failure_and_a_rehearsal_that_says_so_is_not() {
    let report = |unrestarted: Option<&str>, held: bool| {
        Outcome::Settings(lemonfiber_core::model::SettingsReport {
            settings: Vec::new(),
            secrets: Vec::new(),
            change: None,
            entered: Some(lemonfiber_core::model::SecretEntered {
                secret: "gluetun:wireguard-key".to_owned(),
                whose: lemonfiber_core::model::Owner::Namespace {
                    namespace: "gluetun".to_owned(),
                },
                held,
                restarts: Vec::new(),
                starts: vec!["gluetun".to_owned()],
                deferred: Vec::new(),
                unrestarted: unrestarted.map(Into::into),
                proved: Vec::new(),
                stopped: Vec::new(),
                unstopped: Vec::new(),
                unchecked: Vec::new(),
                unasked: None,
                claimed: Vec::new(),
            }),
            rehearsed: false,
            unvetted: None,
            waiting: Vec::new(),
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
        })
    };
    assert_eq!(
        shown(settled(&report(None, true))),
        shown(std::process::ExitCode::SUCCESS)
    );
    assert_eq!(
        shown(settled(&report(Some("the engine is not running"), true))),
        shown(std::process::ExitCode::from(FAILURE))
    );
    assert_eq!(
        shown(settled(&report(Some("what runs could not be read"), false))),
        shown(std::process::ExitCode::SUCCESS)
    );
}

#[test]
fn a_secret_whose_owed_proofs_did_not_hold_or_went_unasked_is_a_failure() {
    let report = |stopped: Vec<String>,
                  unstopped: Vec<lemonfiber_core::model::Unstopped>,
                  unasked: Option<&str>| {
        Outcome::Settings(lemonfiber_core::model::SettingsReport {
            settings: Vec::new(),
            secrets: Vec::new(),
            change: None,
            entered: Some(lemonfiber_core::model::SecretEntered {
                secret: "wireguard:private-key".to_owned(),
                whose: lemonfiber_core::model::Owner::Namespace {
                    namespace: "wireguard".to_owned(),
                },
                held: true,
                restarts: Vec::new(),
                starts: vec!["wireguard".to_owned()],
                deferred: Vec::new(),
                unrestarted: None,
                proved: Vec::new(),
                stopped,
                unstopped,
                unchecked: Vec::new(),
                unasked: unasked.map(str::to_owned),
                claimed: Vec::new(),
            }),
            rehearsed: false,
            unvetted: None,
            waiting: Vec::new(),
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
        })
    };
    assert_eq!(
        shown(settled(&report(Vec::new(), Vec::new(), None))),
        shown(std::process::ExitCode::SUCCESS)
    );
    assert_eq!(
        shown(settled(&report(
            vec!["wireguard".to_owned()],
            Vec::new(),
            None
        ))),
        shown(std::process::ExitCode::from(FAILURE))
    );
    assert_eq!(
        shown(settled(&report(
            Vec::new(),
            vec![lemonfiber_core::model::Unstopped {
                service: "wireguard".to_owned(),
                because: "docker was not found".to_owned(),
            }],
            None
        ))),
        shown(std::process::ExitCode::from(FAILURE))
    );
    assert_eq!(
        shown(settled(&report(
            Vec::new(),
            Vec::new(),
            Some("the record of what is installed could not be read")
        ))),
        shown(std::process::ExitCode::from(FAILURE))
    );
}

#[test]
fn a_setting_refused_by_name_is_a_validation_failure_and_one_a_reader_missed_a_failure() {
    use lemonfiber_core::reconfigure::{Consent, Review};
    let reaching = |review: Option<Review>, consumers| {
        Outcome::Config(lemonfiber_core::model::ConfigReport {
            settings: Vec::new(),
            decisions: Vec::new(),
            unmanaged: Vec::new(),
            unmanaged_more: 0,
            changed: false,
            rehearsed: false,
            consequence: None,
            review,
            consumers,
        })
    };
    let report = |review| reaching(review, Vec::new());
    let consent = Consent {
        yes: lemonfiber_core::reconfigure::Yes::Agreed,
        rehearsing: false,
    };
    let proposed = || Review::proposed("medusa:thetvdb-lookup", None, "tvmaze", &consent);
    let refused = proposed().blocked("nothing reads it");
    assert_eq!(
        shown(settled(&report(Some(refused)))),
        shown(std::process::ExitCode::from(VALIDATION))
    );
    for arrived in [None, Some(proposed())] {
        assert_eq!(
            shown(settled(&report(arrived))),
            shown(std::process::ExitCode::SUCCESS)
        );
    }
    let fell = lemonfiber_core::credential::Propagation::failed("gluetun", "it did not come up");
    assert_eq!(
        shown(settled(&reaching(Some(proposed()), vec![fell]))),
        shown(std::process::ExitCode::from(FAILURE))
    );
}
