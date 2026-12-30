use super::KEY_CALLABLE;
use crate::actions::named::tests::everything;
use crate::actions::named::{carried, OFFERED};
use crate::actions::Arguments;
use crate::entitled::callable_by_a_key;

/// The published list and the rule that decides are the same list.
///
/// Every action is reached from nothing, from a full carrier and from a full carrier
/// agreed to, and is callable by a key if any of those reaches a command the rule lets
/// a key call. A name published that no key could call would send a program to a
/// refusal; an action a key can call that is not published is one an operator was
/// never told about.
#[test]
fn what_a_key_may_call_is_exactly_what_is_published() {
    let callable: Vec<&str> = OFFERED
        .iter()
        .copied()
        .filter(|action| {
            [Arguments::default(), everything(false), everything(true)]
                .into_iter()
                .filter_map(|given| carried(action, given).ok())
                .any(|command| callable_by_a_key(&command))
        })
        .collect();
    let mut published: Vec<&str> = KEY_CALLABLE.iter().map(|by| by.action).collect();
    let mut reached = callable.clone();
    published.sort_unstable();
    reached.sort_unstable();
    assert_eq!(reached, published);
}

/// Everything about the operator's own media server is asked by the operator signed in, and so
/// is the setting one of its actions records.
#[test]
fn no_key_acts_on_the_operators_own_media_server() {
    for action in [
        "media-server-connect",
        "media-server-address",
        "media-server-let-in",
        "media-server-folder",
        "media-server-disconnect",
        "settings-set",
        "settings-clear",
    ] {
        let command = carried(action, everything(true));
        assert!(
            command.is_ok_and(|command| !callable_by_a_key(&command)),
            "{action}"
        );
    }
}

/// A key may not accept a disturbing check's offer: only the operator says yes to
/// taking the system down, even where diagnosing it is a key's to ask.
#[test]
fn a_key_may_diagnose_but_not_accept_what_a_diagnosis_offers() {
    let accepting = carried("accept", everything(true));
    assert!(accepting.is_ok_and(|command| !callable_by_a_key(&command)));
    let widened = Arguments {
        disruptive: true.into(),
        ..Arguments::default()
    };
    let diagnosing = carried("diagnose", widened);
    assert!(diagnosing.is_ok_and(|command| callable_by_a_key(&command)));
}

/// A restart and a pause or a resume leave the stack where one call left it, however
/// often they are asked, while an update and a disturbing diagnosis can each leave it
/// somewhere a first call did not, so only the first three are published as safe to
/// repeat.
#[test]
fn only_what_a_second_call_leaves_where_the_first_did_is_published_as_idempotent() {
    let repeatable: Vec<&str> = KEY_CALLABLE
        .iter()
        .filter(|by| by.idempotent)
        .map(|by| by.action)
        .collect();
    assert_eq!(
        repeatable,
        ["restart", "downloads-pause", "downloads-resume"]
    );
}

/// Only an action that can be rehearsed has an offer to answer, and every key-callable
/// one that can be rehearsed answers one.
#[test]
fn a_key_callable_action_answers_an_offer_exactly_where_it_can_be_rehearsed() {
    for callable in crate::contract::Contract::describe().key_callable {
        assert_eq!(
            callable.moved.is_some(),
            callable.rehearsal,
            "{}",
            callable.action
        );
        if let Some(code) = callable.moved {
            assert!(
                lemonfiber_core::agreement::MOVED
                    .iter()
                    .any(|moved| moved.as_str() == code),
                "{code} is not a published moved offer"
            );
        }
    }
}
