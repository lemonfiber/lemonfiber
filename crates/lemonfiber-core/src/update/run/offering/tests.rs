use std::collections::BTreeSet;

use super::{moved, offered, since};

/// Each of `services` by name.
fn named(services: &[&str]) -> Vec<String> {
    services.iter().map(|one| (*one).to_owned()).collect()
}

/// What changed between an update that stopped `then` and one that stops `now`.
fn between(then: &[&str], now: &[&str]) -> Vec<String> {
    let (then, now) = (named(then), named(now));
    let known: BTreeSet<String> = then.iter().chain(&now).cloned().collect();
    since(
        &offered(&[], &[], &then),
        &offered(&[], &[], &now),
        &now,
        &known,
    )
}

/// One step named differently is a different offer, and the same steps are the same one.
#[test]
fn an_offer_names_every_step_it_was_made_over() {
    let step = |target: &str| crate::update::Change {
        service: "sonarr".to_owned(),
        current: "4.0.1".to_owned(),
        target: target.to_owned(),
        jump: crate::migration::version::Jump::Patch,
        irreversible: false,
        refused: false,
        because: String::new(),
    };
    let offer = offered(&[step("4.0.2")], &[], &[]);
    assert_eq!(offer, offered(&[step("4.0.2")], &[], &[]));
    assert_ne!(offer, offered(&[step("4.0.3")], &[], &[]));
    assert_ne!(offer, offered(&[], &[], &[]));
    let moving = ["jellyfin".to_owned(), "1a2b".to_owned()];
    assert_ne!(offer, offered(&[step("4.0.2")], &moving, &[]));
    assert_ne!(
        offered(&[step("4.0.2")], &moving, &[]),
        offered(
            &[step("4.0.2")],
            &["jellyfin".to_owned(), "3c4d".to_owned()],
            &[]
        )
    );
}

/// A refusal names each service that was started or stopped since, and the steps where they are
/// others.
#[test]
fn what_changed_since_an_offer_was_read_is_named() {
    assert_eq!(
        between(&["caddy", "sonarr"], &["caddy", "jellyfin"]),
        ["jellyfin was started", "sonarr stopped"]
    );
    assert!(between(&["caddy"], &["caddy"]).is_empty());
    assert_eq!(
        since("ffffffff", &offered(&[], &[], &[]), &[], &BTreeSet::new()),
        ["the steps it would take changed"]
    );
}

/// The refusal says what changed and the command that reads the update again, also where the
/// service that stopped is one nothing declares any more.
#[test]
fn a_refusal_says_what_changed_and_how_to_look_again() {
    let said = |since: &[&str]| {
        let refused = moved("one", "another", &named(since));
        let looks_again = refused
            .remedies
            .iter()
            .any(|remedy| remedy.detail.as_deref() == Some("lemonfiber update stack"));
        (refused.meaning, looks_again)
    };

    let (named, looks_again) = said(&["jellyfin was started"]);
    assert!(named.contains("jellyfin was started"), "{named}");
    assert!(looks_again);
    let (unnamed, _) = said(&[]);
    assert!(unnamed.contains("not what it said it would"), "{unnamed}");
}
