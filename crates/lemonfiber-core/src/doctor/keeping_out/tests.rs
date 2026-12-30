use std::sync::Arc;

use lemonfiber_fixtures::guarded::Kept;

use super::{holder, Beside, Guard, GuardedKeysCheck, BESIDE, TRIED, UNREFUSED};
use crate::app_keys::{DECLINE_APP, GATE_APP};
use crate::doctor::{Category, Check, Verdict};
use crate::error::Problem;
use crate::ports::digest::sha256;
use crate::ports::service::{Guarded, Tried};

/// 2026-10-05T00:00:00Z, in seconds since the Unix epoch.
const MIDNIGHT: u64 = 1_791_158_400;

/// A guard refusing `keys`, `tries` made to use one.
fn refusing(keys: Vec<String>, tries: Vec<Tried>) -> Kept {
    Kept::default()
        .enforcing(Guarded {
            kept_out: keys,
            ..lemonfiber_fixtures::upstream::stream::guarded()
        })
        .tried(tries)
}

/// A guard that keeps keys out, answering as `answering` does, both services holding one.
fn guard(answering: Kept) -> Guard {
    Guard {
        plugin: Some("door".to_owned()),
        keeps: true,
        service: Some(Arc::new(answering)),
        keys: vec![
            (holder(DECLINE_APP), sha256("decline")),
            (holder(GATE_APP), sha256("gate")),
        ],
        whole: true,
        beside: Vec::new(),
    }
}

fn both() -> Vec<String> {
    vec![sha256("decline"), sha256("gate")]
}

fn tried(key: &str, times: u64) -> Tried {
    Tried {
        key: sha256(key),
        from: "192.168.1.7".to_owned(),
        first: MIDNIGHT,
        last: MIDNIGHT + 60,
        times,
    }
}

async fn verdicts(guard: Option<Guard>) -> Vec<Verdict> {
    let check = GuardedKeysCheck::new(Ok(guard));
    assert_eq!(check.category(), Category::Services);
    let found = check.run().await;
    assert!(found.iter().all(|one| one.check == "services.guarded-keys"));
    found.into_iter().map(|one| one.verdict).collect()
}

fn warned(verdicts: &[Verdict]) -> Vec<&Problem> {
    verdicts
        .iter()
        .filter_map(|verdict| match verdict {
            Verdict::Warn(problem) => Some(problem),
            _ => None,
        })
        .collect()
}

fn said(problem: &Problem) -> String {
    format!("{problem:?}")
}

/// A guard holding nothing yet lets nobody in, with a key or without.
#[tokio::test]
async fn a_guard_that_holds_nothing_yet_refuses_each() {
    let found = verdicts(Some(guard(Kept::default()))).await;
    assert!(
        matches!(found.as_slice(), [Verdict::Pass { note: Some(note) }]
            if note.contains("refuses each")),
        "{found:?}"
    );
}

#[tokio::test]
async fn a_stack_without_a_guard_has_nothing_to_refuse_a_key() {
    let verdicts = verdicts(None).await;
    assert!(matches!(verdicts.as_slice(), [Verdict::Skipped { .. }]));
}

#[tokio::test]
async fn a_guard_that_refuses_no_key_is_said_with_how_to_update_it() {
    for (plugin, updating) in [(Some("door".to_owned()), true), (None, false)] {
        let verdicts = verdicts(Some(Guard {
            plugin,
            keeps: false,
            service: None,
            keys: Vec::new(),
            whole: true,
            beside: Vec::new(),
        }))
        .await;
        let warned = warned(&verdicts);
        let [one] = warned.as_slice() else {
            unreachable!("one warning: {verdicts:?}");
        };
        assert_eq!(one.code, UNREFUSED);
        assert_eq!(
            said(one).contains("lemonfiber plugin update door"),
            updating
        );
    }
}

#[tokio::test]
async fn a_guard_refusing_each_passes_saying_what_it_never_sees() {
    let verdicts = verdicts(Some(guard(refusing(both(), Vec::new())))).await;
    assert!(
        matches!(verdicts.as_slice(), [Verdict::Pass { note: Some(note) }]
            if note.contains("inside the stack's networks or on this machine")),
        "{verdicts:?}"
    );
}

#[tokio::test]
async fn each_try_names_the_service_the_address_and_the_command_that_replaces_the_key() {
    let tries = vec![tried("gate", 3), tried("decline", 1), tried("older", 2)];
    let verdicts = verdicts(Some(guard(refusing(both(), tries)))).await;
    let warned = warned(&verdicts);
    let [gate, decline, older] = warned.as_slice() else {
        unreachable!("three warnings: {verdicts:?}");
    };
    assert!(warned.iter().all(|one| one.code == TRIED));
    for (one, words) in [
        (
            gate,
            [
                "the request gate's",
                "192.168.1.7 3 times",
                "--rotate request-gate/upstreams.json#jellyfin",
            ],
        ),
        (
            decline,
            [
                "the decline service's",
                "192.168.1.7 once",
                crate::app::credentials::DECLINE_KEY,
            ],
        ),
        (
            older,
            [
                "no longer finds",
                "192.168.1.7 2 times",
                "what runs at that address",
            ],
        ),
    ] {
        for word in words {
            assert!(said(one).contains(word), "{word}: {one:?}");
        }
        assert!(said(one).contains("inside the stack's networks"));
        assert!(!said(one).contains(&sha256("gate")));
    }
}

#[tokio::test]
async fn a_key_the_guard_answers_it_does_not_refuse_is_named_by_its_service() {
    let refused = vec![sha256("decline")];
    let verdicts = verdicts(Some(guard(refusing(refused, Vec::new())))).await;
    let warned = warned(&verdicts);
    let [one] = warned.as_slice() else {
        unreachable!("one warning: {verdicts:?}");
    };
    assert_eq!(one.code, UNREFUSED);
    assert!(said(one).contains("the request gate's"));
    assert!(said(one).contains("lemonfiber seed"));
}

#[tokio::test]
async fn a_guard_or_a_key_list_that_cannot_be_read_is_unverified() {
    let unasked = Guard {
        service: None,
        ..guard(Kept::default())
    };
    let unlisted = Guard {
        whole: false,
        ..guard(refusing(both(), Vec::new()))
    };
    let untold = guard(refusing(both(), Vec::new()).untold());
    let untried = guard(refusing(both(), Vec::new()).unlisted());
    for guard in [unasked, untold, untried, unlisted] {
        let verdicts = verdicts(Some(guard)).await;
        assert!(
            matches!(verdicts.as_slice(), [Verdict::Unverified { .. }]),
            "{verdicts:?}"
        );
    }
}

#[tokio::test]
async fn several_guards_and_none_chosen_is_unverified_saying_how_to_choose() {
    let why = "door and another each guard, choose one".to_owned();
    let found = GuardedKeysCheck::new(Err(why.clone())).run().await;
    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict,
            Verdict::Unverified { reason, remedy } if *reason == why
                && remedy.detail.as_deref() == Some("lemonfiber wiring fill"))),
        "{found:?}"
    );
}

/// A list one media server did not give leaves the keys another gave judged, and says that
/// more may be there.
#[tokio::test]
async fn a_key_is_judged_though_another_servers_list_cannot_be_read() {
    let found = verdicts(Some(Guard {
        whole: false,
        ..guard(refusing(vec![sha256("decline")], Vec::new()))
    }))
    .await;
    assert!(
        matches!(found.as_slice(), [Verdict::Warn(one), Verdict::Unverified { .. }]
            if one.code == UNREFUSED && said(one).contains("the request gate's")),
        "{found:?}"
    );
}

#[tokio::test]
async fn another_guard_that_still_enforces_is_warned_of_with_what_takes_it_away() {
    for plugin in [Some("another".to_owned()), None] {
        let found = verdicts(Some(Guard {
            beside: vec![Beside {
                said: "Another still enforces".to_owned(),
                plugin: plugin.clone(),
            }],
            ..guard(refusing(both(), Vec::new()))
        }))
        .await;
        assert!(
            matches!(found.as_slice(), [Verdict::Pass { .. }, Verdict::Warn(one)]
                if one.code == BESIDE
                    && said(one).contains("Another still enforces")
                    && said(one).contains("lemonfiber plugin remove another") == plugin.is_some()),
            "{found:?}"
        );
    }
}
