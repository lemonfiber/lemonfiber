use std::sync::Arc;

use lemonfiber_fixtures::guarded::Kept;

use super::{
    holder, Beside, Contested, Guard, GuardedKeysCheck, Key, BESIDE, OWED, SHUT, TRIED, UNREFUSED,
};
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
            key(DECLINE_APP, "decline", None),
            key(GATE_APP, "gate", None),
            key(GATE_APP, "former", Some("jellyfin")),
        ],
        whole: true,
        owed: false,
        beside: Vec::new(),
    }
}

/// The key `key` made for `app`, at `former` where its service uses another server now.
fn key(app: &str, key: &str, former: Option<&str>) -> Key {
    Key {
        holder: holder(app),
        hash: sha256(key),
        former: former.map(str::to_owned),
    }
}

fn both() -> Vec<String> {
    vec![sha256("decline"), sha256("gate"), sha256("former")]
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
    let check = GuardedKeysCheck::new(Ok(guard), Vec::new());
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

/// A guard holding nothing yet lets nobody in, with a key or without, which shuts the
/// household out.
#[tokio::test]
async fn a_guard_that_holds_nothing_yet_is_said_to_let_nobody_in() {
    let found = verdicts(Some(guard(Kept::default()))).await;
    assert!(
        matches!(found.as_slice(), [Verdict::Warn(one)] if one.code == SHUT
            && said(one).contains("lets nobody in") && said(one).contains("lemonfiber seed")),
        "{found:?}"
    );
}

/// A guard owed what it enforces since a restore is said once with the command, whether it holds
/// something, holds nothing or cannot be asked.
#[tokio::test]
async fn a_guard_owed_what_it_enforces_since_a_restore_is_said() {
    let unasked = Guard {
        service: None,
        ..guard(Kept::default())
    };
    for (guard, code) in [
        (guard(refusing(both(), Vec::new())), OWED),
        (guard(Kept::default()), SHUT),
        (unasked, OWED),
    ] {
        let found = verdicts(Some(Guard {
            owed: true,
            ..guard
        }))
        .await;
        let named: Vec<_> = warned(&found)
            .into_iter()
            .filter(|one| said(one).contains("lemonfiber seed"))
            .map(|one| one.code)
            .collect();
        assert_eq!(named, [code], "{found:?}");
    }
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
            owed: false,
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
    let refused = vec![sha256("decline"), sha256("former")];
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
        owed: false,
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
    let contested = Contested {
        said: why.clone(),
        choosing: "lemonfiber wiring fill stream.guard door".to_owned(),
    };
    let found = GuardedKeysCheck::new(Err(contested), Vec::new())
        .run()
        .await;
    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict,
            Verdict::Unverified { reason, remedy } if *reason == why
                && remedy.detail.as_deref() == Some("lemonfiber wiring fill stream.guard door"))),
        "{found:?}"
    );
}

/// A list one media server did not give leaves the keys another gave judged, and says that
/// more may be there.
#[tokio::test]
async fn a_key_is_judged_though_another_servers_list_cannot_be_read() {
    let found = verdicts(Some(Guard {
        whole: false,
        owed: false,
        ..guard(refusing(
            vec![sha256("decline"), sha256("former")],
            Vec::new(),
        ))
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
                choosing: "lemonfiber wiring fill stream.guard another".to_owned(),
            }],
            ..guard(refusing(both(), Vec::new()))
        }))
        .await;
        assert!(
            matches!(found.as_slice(), [Verdict::Pass { .. }, Verdict::Warn(one)]
                if one.code == BESIDE
                    && said(one).contains("Another still enforces")
                    && said(one).contains("lemonfiber wiring fill stream.guard another")
                    && said(one).contains("lemonfiber plugin remove another") == plugin.is_some()),
            "{found:?}"
        );
    }
}

/// A try with a key its service left at a former server names that server and the seed that
/// revokes it there, and no command that replaces another key.
#[tokio::test]
async fn a_try_with_a_key_at_a_former_server_names_that_server_and_what_revokes_it() {
    let found = verdicts(Some(guard(refusing(both(), vec![tried("former", 1)])))).await;
    let warned = warned(&found);
    let [one] = warned.as_slice() else {
        unreachable!("one warning: {found:?}");
    };
    assert_eq!(one.code, TRIED);
    for word in ["former key at jellyfin", "lemonfiber seed"] {
        assert!(said(one).contains(word), "{word}: {one:?}");
    }
    assert!(!said(one).contains("--rotate"), "{one:?}");
}

/// While a media server does not list its keys, a try with one that is not known may be with
/// one in use, so both are named to replace.
#[tokio::test]
async fn a_try_with_a_key_that_could_not_be_read_names_how_to_replace_both() {
    let found = verdicts(Some(Guard {
        whole: false,
        owed: false,
        ..guard(refusing(both(), vec![tried("older", 1), tried("gate", 1)]))
    }))
    .await;
    let warned = warned(&found);
    let [unknown, gate] = warned.as_slice() else {
        unreachable!("two warnings: {found:?}");
    };
    assert!(said(unknown).contains("could not be read"), "{unknown:?}");
    assert!(!said(unknown).contains("no longer"), "{unknown:?}");
    for app in [DECLINE_APP, GATE_APP] {
        let rotate = crate::plugin::rotate_command(holder(app).credential);
        assert!(said(unknown).contains(&rotate), "{rotate}: {unknown:?}");
    }
    assert!(said(gate).contains("the request gate's media server key"));
}

/// What is said of a guard the operator declared unmanaged stands beside the one in force and
/// alone, with no command that would not tell it.
#[tokio::test]
async fn an_unmanaged_guard_is_said_with_what_its_operator_can_do() {
    let theirs = || vec!["you declared theirs unmanaged".to_owned()];
    for guard in [None, Some(guard(refusing(both(), Vec::new())))] {
        let beside = usize::from(guard.is_some());
        let found = GuardedKeysCheck::new(Ok(guard), theirs()).run().await;
        assert_eq!(found.len(), beside + 1, "{found:?}");
        assert!(
            matches!(found.last().map(|one| &one.verdict),
                Some(Verdict::Unverified { reason, remedy })
                    if reason.contains("theirs unmanaged")
                        && remedy.action.contains("SHA-256")
                        && remedy.detail.is_none()),
            "{found:?}"
        );
    }
}
