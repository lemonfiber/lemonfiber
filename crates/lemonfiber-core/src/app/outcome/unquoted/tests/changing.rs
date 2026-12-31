use super::{assert_unquoted, left, told, why};
use crate::app::putting_back::{Noted, Reversal};
use crate::app::Outcome;
use crate::credential::{
    Given, GrantState, Granted, Inventory, Propagation, Revoked, Rotation, Settled,
};
use crate::model::{
    ConfigReport, FirstStart, Owner, ResetReport, SecretEntered, SettingChange, SettingsReport,
    SubstitutionReport, Unchecked, Unclaimed, Unran,
};
use crate::plugin::{Install, Installs, Proving, Removal, Reproof, Update, Whose};
use crate::reconfigure::{Consent, Review};
use crate::test_support::an_installed;
use crate::wiring::Substitution;

/// A part whose owner could not be checked, quoting a line.
fn unchecked() -> Vec<Unchecked> {
    vec![Unchecked {
        service: "reader".to_owned(),
        adapter: "reader-adapter".to_owned(),
        why: why(),
    }]
}

/// A proof that established nothing, with a line its service wrote.
fn proved() -> Vec<Proving> {
    let mut proof = crate::plugin::speaking("server");
    proof.said = vec!["a line it wrote".to_owned()];
    vec![proof]
}

/// A reversal noting a service that did not come up again, quoting a line.
fn reversal() -> Reversal {
    Reversal {
        noted: vec![Noted {
            target: "server".to_owned(),
            because: why(),
        }],
        ..Reversal::default()
    }
}

/// `outcome` quotes `lines` to the operator and none to a key or a member.
pub(super) fn assert_operators(outcome: &Outcome, lines: usize) {
    let [key, member, operator] = told(outcome);
    assert_eq!(
        operator.matches("a line it wrote").count(),
        lines,
        "{operator}"
    );
    for theirs in [key, member] {
        assert!(!theirs.contains("a line it wrote"), "{theirs}");
    }
}

/// **What a changed setting and an entered secret left quotes a service's lines to the operator
/// alone**, wherever in the answer they stand.
#[test]
fn a_setting_or_a_secret_reaches_a_key_without_the_lines_it_quotes() {
    let (unsettled, guards) = left();
    let change = SettingChange {
        settings: Vec::new(),
        regenerates: Vec::new(),
        restarts: Vec::new(),
        starts: Vec::new(),
        deferred: Vec::new(),
        applied: true,
        agreement: String::new(),
        unrestarted: Some(why()),
        waiting: Vec::new(),
        claimed: Vec::new(),
        proved: proved(),
        stopped: Vec::new(),
        unstopped: Vec::new(),
        unchecked: unchecked(),
        unasked: None,
    };
    let entered = SecretEntered {
        secret: "A_SECRET".to_owned(),
        whose: Owner::Core,
        held: true,
        restarts: Vec::new(),
        starts: Vec::new(),
        deferred: Vec::new(),
        unrestarted: Some(why()),
        claimed: Vec::new(),
        proved: proved(),
        stopped: Vec::new(),
        unstopped: Vec::new(),
        unchecked: unchecked(),
        unasked: None,
    };
    let report = SettingsReport {
        settings: Vec::new(),
        secrets: Vec::new(),
        change: Some(change),
        entered: Some(entered),
        waiting: Vec::new(),
        rehearsed: false,
        unvetted: None,
        unsettled,
        guards,
        watched: None,
    };

    assert_operators(&Outcome::Settings(report), 8);
}

/// **A value that was not written, or that did not reach what reads it, quotes a service's
/// lines to the operator alone.**
#[test]
fn a_value_that_did_not_reach_its_readers_reaches_a_key_without_the_lines_it_quotes() {
    let consent = Consent {
        settled: true,
        rehearsing: false,
    };
    let review = Review::proposed("PUID", None, "1000", &consent).blocked(why());
    let report = ConfigReport {
        settings: Vec::new(),
        decisions: Vec::new(),
        unmanaged: Vec::new(),
        unmanaged_more: 0,
        changed: false,
        rehearsed: false,
        consequence: None,
        review: Some(review),
        consumers: vec![Propagation::failed("server", why())],
    };

    assert_unquoted(&Outcome::Config(report), 2);
}

/// **A grant given or ended and a credential not replaced quote a service's lines to the
/// operator alone.**
#[test]
fn a_credential_reaches_a_key_without_the_lines_its_answer_quotes() {
    let grant = Granted {
        plugin: "reader".to_owned(),
        credential: "A_SECRET".to_owned(),
        owner: Whose::Operator,
        of: None,
        serves: "indexer.search".to_owned(),
        asks: None,
        state: GrantState::Granted,
        at: None,
    };
    let mut refused = Rotation::stopped("a key", Settled::Refused { detail: why() });
    refused.consumers = vec![Propagation::failed("server", why())];
    let mut inventory = Inventory::of(Vec::new()).after(refused);
    inventory.granted = Some(Given {
        grant: grant.clone(),
        restarts: Vec::new(),
        agreement: String::new(),
        given: true,
        unrestarted: Some(why()),
        core: None,
    });
    inventory.revoked = Some(Revoked {
        grant: Some(grant),
        restarts: Vec::new(),
        agreement: String::new(),
        ended: true,
        held: true,
        rotate: None,
        unrestarted: Some(why()),
        keys: Vec::new(),
    });

    assert_unquoted(&Outcome::Credentials(inventory), 4);
    assert_unquoted(&Outcome::Credentials(Inventory::of(Vec::new())), 0);
}

/// **A part chosen, a reset and an undo quote a service's lines to the operator alone.**
#[test]
fn a_part_chosen_a_reset_and_an_undo_reach_a_key_without_the_lines_they_quote() {
    let (unsettled, guards) = left();
    let chosen = SubstitutionReport {
        substitution: Substitution {
            capability: "indexer.search".to_owned(),
            was: None,
            now: "server".to_owned(),
            asked_by: Vec::new(),
            along: Vec::new(),
            leaves_unfilled: Vec::new(),
            leaves_behind: Vec::new(),
            stops: Vec::new(),
            starts: Vec::new(),
            stops_called: Vec::new(),
            starts_called: Vec::new(),
            setting: "FILLS_INDEXER_SEARCH".to_owned(),
            why: None,
        },
        applied: true,
        agreement: String::new(),
        rehearsed: false,
        unvetted: None,
        noted: Vec::new(),
        unran: vec![Unran {
            service: "server".to_owned(),
            because: why(),
        }],
        unsettled: unsettled.clone(),
        guards: guards.clone(),
        ended: Vec::new(),
        signing_in: None,
        created_again: Vec::new(),
        restarts: Vec::new(),
        watched: None,
    };
    let reset = ResetReport {
        unsettled,
        guards,
        ..ResetReport::default()
    };

    assert_unquoted(&Outcome::Substitution(chosen), 3);
    assert_unquoted(&Outcome::Reset(reset), 2);
    let undone = Reversal {
        unsettled: left().0,
        ..reversal()
    };
    assert_unquoted(&Outcome::Undo(undone), 2);
}

/// An install with a proof and a reversal, each quoting a line.
pub(super) fn an_install() -> Install {
    Install {
        would: an_installed("reader", Vec::new()),
        recorded: false,
        changes: Vec::new(),
        proofs: proved(),
        against: None,
        verified: None,
        contests: Vec::new(),
        standing_by: Vec::new(),
        asks: Vec::new(),
        overrides: Vec::new(),
        reversed: Some(reversal()),
        recipes_ran: Vec::new(),
        taking: Vec::new(),
        granting: Vec::new(),
        sharing: Vec::new(),
        waiting: Vec::new(),
        restarts: Vec::new(),
        awaits: Vec::new(),
        ended: Vec::new(),
        secured: None,
        core: None,
        reaching: Vec::new(),
    }
}

/// **An install, an update, a removal and a plugin proved again quote a service's lines to the
/// operator alone.**
#[test]
fn a_plugins_answer_reaches_a_key_without_the_lines_it_quotes() {
    let (unsettled, guards) = left();
    let installs = Installs {
        install: Some(Box::new(an_install())),
        update: Some(Box::new(Update {
            plugin: "reader".to_owned(),
            from: "1.0.0".to_owned(),
            to: "1.1.0".to_owned(),
            interrupts: Vec::new(),
            went_back: reversal(),
            install: an_install(),
            steps: Vec::new(),
            reshipped: Vec::new(),
            stopped: None,
            restored: None,
        })),
        removal: Some(Removal {
            plugin: "reader".to_owned(),
            interrupts: Vec::new(),
            leaves: Vec::new(),
            removed: true,
            went_back: reversal(),
            ended: Vec::new(),
        }),
        proof: Some(Reproof {
            plugin: "reader".to_owned(),
            proofs: proved(),
            kept: Vec::new(),
            asked: true,
            cleared: false,
            starts: Vec::new(),
            runs: Vec::new(),
            unstarted: Some(why()),
            first: FirstStart {
                unclaimed: vec![Unclaimed {
                    service: "server".to_owned(),
                    adapter: None,
                    why: why(),
                }],
                ..FirstStart::default()
            },
        }),
        unsettled,
        guards,
        ..Installs::default()
    };

    assert_operators(&Outcome::Plugins(installs), 11);
}
