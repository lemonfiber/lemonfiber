//! What an act on a plugin exits with.

use super::*;

/// Having adopted, and having only said what adopting would come to, are both the
/// command doing what it was asked.
/// An ask nothing fills is a stack that will not wire, and a script asking what
/// this stack wires to what is asking exactly that. It is the operator's own
/// configuration to fix, so it earns the code that says so rather than the one
/// One plugin's record, as an install settles it.
fn komga() -> lemonfiber_core::plugin::Installed {
    lemonfiber_core::plugin::Installed {
        granted: Vec::new(),
        declined: Vec::new(),
        plugin: "komga".to_owned(),
        version: "1.2.0".to_owned(),
        name: None,
        description: None,
        services: Vec::new(),
        provides: Vec::new(),
        contributions: Vec::new(),
        run_proofs: Vec::new(),
        request_proofs: Vec::new(),
        owed: Vec::new(),
        marked: Vec::new(),
        declared: lemonfiber_core::plugin::Declaration::default(),
        recipes: Vec::new(),
        from: String::new(),
        revision: String::new(),
        signed: String::new(),
        images: Vec::new(),
        manifest: String::new(),
        tree: String::new(),
        installed_at: None,
        forms: Vec::new(),
    }
}

/// What an install came to, with whatever the case under test needs of it.
fn installed(
    recorded: bool,
    reversed: Option<lemonfiber_core::app::putting_back::Reversal>,
) -> Outcome {
    Outcome::Plugins(lemonfiber_core::plugin::Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(lemonfiber_core::plugin::Install {
            would: komga(),
            recorded,
            changes: Vec::new(),
            proofs: Vec::new(),
            against: None,
            verified: None,
            overrides: Vec::new(),
            reversed,
            asks: Vec::new(),
            contests: Vec::new(),
            standing_by: Vec::new(),
            recipes_ran: Vec::new(),
            awaits: Vec::new(),
            ended: Vec::new(),
            taking: Vec::new(),
            granting: Vec::new(),
            sharing: Vec::new(),
            restarts: Vec::new(),
            waiting: Vec::new(),
            secured: None,
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
}

/// An install that was put back arrives as a report rather than as a refusal, and
/// a script reading its status would otherwise be told an install succeeded by the
/// very run whose whole subject is that it did not.
#[test]
fn an_install_that_was_put_back_exits_as_a_refusal_rather_than_a_report() {
    assert_eq!(
        shown(settled(&installed(true, None))),
        success(),
        "an install that held"
    );
    assert_eq!(
        shown(settled(&installed(false, None))),
        success(),
        "a rehearsal, which was asked to report and did"
    );
    assert_eq!(
        shown(settled(&installed(
            false,
            Some(lemonfiber_core::app::putting_back::Reversal::default())
        ))),
        shown(std::process::ExitCode::from(VALIDATION)),
        "and one whose proofs did not hold"
    );
}

/// A proof asked again that did not hold leaves the plugin filling nothing it was
/// kept from, which a script must not read as done; a reading and a pass succeed.
#[test]
fn only_a_proof_asked_again_that_did_not_hold_is_a_refusal() {
    let proved = |asked: bool, cleared: bool| {
        Outcome::Plugins(lemonfiber_core::plugin::Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: Some(lemonfiber_core::plugin::Reproof {
                plugin: "komga".to_owned(),
                proofs: Vec::new(),
                kept: Vec::new(),
                asked,
                cleared,
            }),
            rehearsed: false,
            agreement: None,
            removal: None,
            installed: Vec::new(),
            install: None,
            update: None,
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
            unproxied: false,
            carried_over: lemonfiber_core::model::CarriedOver::default(),
        })
    };
    assert_eq!(shown(settled(&proved(false, false))), success());
    assert_eq!(shown(settled(&proved(true, true))), success());
    assert_eq!(
        shown(settled(&proved(true, false))),
        shown(std::process::ExitCode::from(VALIDATION))
    );
}

/// A removal that could not put everything back has left something on the machine
/// with nothing recording it, and *some of it worked* is the sentence a script must
/// not read as success.
#[test]
fn a_removal_that_left_something_standing_exits_as_a_refusal() {
    let taking = |removed: bool, left: Vec<lemonfiber_core::app::putting_back::Left>| {
        Outcome::Plugins(lemonfiber_core::plugin::Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: None,
            rehearsed: false,
            agreement: None,
            installed: Vec::new(),
            install: None,
            removal: Some(Box::new(lemonfiber_core::plugin::Removal {
                spared: Vec::new(),
                carried_over: lemonfiber_core::model::CarriedOver::default(),
                plugin: "komga".to_owned(),
                ended: Vec::new(),
                interrupts: vec!["komga".to_owned()],
                leaves: Vec::new(),
                removed,
                went_back: lemonfiber_core::app::putting_back::Reversal {
                    left,
                    ..lemonfiber_core::app::putting_back::Reversal::default()
                },
            })),
            update: None,
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
            unproxied: false,
            carried_over: lemonfiber_core::model::CarriedOver::default(),
        })
    };

    assert_eq!(
        shown(settled(&taking(true, Vec::new()))),
        success(),
        "a removal that put everything back"
    );
    assert_eq!(
        shown(settled(&taking(
            true,
            vec![lemonfiber_core::app::putting_back::Left {
                target: "komga".to_owned(),
                because: "its container could not be taken off".to_owned(),
            }]
        ))),
        shown(std::process::ExitCode::from(VALIDATION)),
        "and one that could not"
    );
    assert_eq!(
        shown(settled(&taking(
            false,
            vec![lemonfiber_core::app::putting_back::Left {
                target: "komga".to_owned(),
                because: "it goes back through a service".to_owned(),
            }]
        ))),
        success(),
        "while a rehearsal names what it could not promise and has changed nothing"
    );
}

/// An update that did not hold exits as a refusal whichever version it left the
/// machine on: a script that asked for the new version and read success would go on
/// as though it had it. One that held, and a rehearsal, succeed.
#[test]
fn an_update_that_did_not_hold_exits_as_a_refusal() {
    let moving = |recorded: bool, restored: bool| {
        Outcome::Plugins(lemonfiber_core::plugin::Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: None,
            rehearsed: false,
            agreement: None,
            installed: Vec::new(),
            install: None,
            removal: None,
            update: Some(Box::new(lemonfiber_core::plugin::Update {
                carried_over: lemonfiber_core::model::CarriedOver::default(),
                plugin: "komga".to_owned(),
                from: "1.2.0".to_owned(),
                to: "1.3.0".to_owned(),
                interrupts: vec!["komga".to_owned()],
                went_back: lemonfiber_core::app::putting_back::Reversal::default(),
                install: lemonfiber_core::plugin::Install {
                    would: komga(),
                    recorded,
                    changes: Vec::new(),
                    proofs: Vec::new(),
                    against: None,
                    verified: None,
                    overrides: Vec::new(),
                    reversed: None,
                    asks: Vec::new(),
                    contests: Vec::new(),
                    standing_by: Vec::new(),
                    recipes_ran: Vec::new(),
                    awaits: Vec::new(),
                    ended: Vec::new(),
                    taking: Vec::new(),
                    granting: Vec::new(),
                    sharing: Vec::new(),
                    restarts: Vec::new(),
                    waiting: Vec::new(),
                    secured: None,
                },
                steps: Vec::new(),
                reshipped: Vec::new(),
                stopped: None,
                restored: restored.then(|| lemonfiber_core::plugin::Restored {
                    version: "1.2.0".to_owned(),
                    placed: true,
                    running: true,
                }),
            })),
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
            unproxied: false,
            carried_over: lemonfiber_core::model::CarriedOver::default(),
        })
    };
    assert_eq!(
        shown(settled(&moving(true, false))),
        success(),
        "one that held"
    );
    assert_eq!(
        shown(settled(&moving(false, false))),
        success(),
        "a rehearsal"
    );
    assert_eq!(
        shown(settled(&moving(false, true))),
        shown(std::process::ExitCode::from(VALIDATION)),
        "and one that did not hold, even with the old version cleanly back"
    );
}

/// A reading is a reading, whatever is installed.
#[test]
fn reading_what_is_installed_always_succeeds() {
    assert_eq!(
        shown(settled(&Outcome::Plugins(
            lemonfiber_core::plugin::Installs {
                installed: vec![komga()],
                ..lemonfiber_core::plugin::Installs::default()
            }
        ))),
        success()
    );
}

/// that means "try again later".
#[test]
fn a_listing_with_an_ask_nothing_fills_exits_as_a_configuration_problem() {
    let whole = lemonfiber_core::model::WiringReport {
        wired: Vec::new(),
        unfilled: Vec::new(),
    };
    assert_eq!(
        settled(&Outcome::Wiring(whole)),
        std::process::ExitCode::SUCCESS
    );

    let broken = lemonfiber_core::model::WiringReport {
        wired: Vec::new(),
        unfilled: vec![lemonfiber_core::wiring::Unfilled {
            native: None,
            files: None,
            by: "seerr".to_owned(),
            capability: "identity.source".to_owned(),
            media_types: Vec::new(),
        }],
    };
    assert_eq!(
        settled(&Outcome::Wiring(broken)),
        std::process::ExitCode::from(VALIDATION)
    );
}
