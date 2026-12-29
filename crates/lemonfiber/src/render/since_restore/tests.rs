use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{AwaitedRestore, KeptFirst, SinceRestore};

use super::since;

/// The backup made first of what a restore replaced.
fn first() -> KeptFirst {
    KeptFirst {
        path: "/backups/first.tar.gz".to_owned(),
        bytes: 2048,
        is_protected: true,
        puts_back: "lemonfiber restore /backups/first.tar.gz".to_owned(),
    }
}

#[test]
fn what_was_restored_is_said_until_it_has_been_healthy() {
    assert_eq!(since(None).text(), "");
    let one = |kept_first| AwaitedRestore {
        restored_at: Instant::from_seconds(1_800_000_000),
        services: vec!["sonarr".to_owned()],
        kept_first,
    };
    let said = since(Some(&SinceRestore {
        ordinary_again: vec!["/backups/old.tar.gz".to_owned()],
        awaiting: vec![one(Some(first())), one(None)],
    }))
    .text();
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    for part in [
        "/backups/old.tar.gz counts as an ordinary backup again.",
        "not healthy since: sonarr.",
        "goes back with lemonfiber restore /backups/first.tar.gz.",
        "you may delete it",
        "nothing leads back.",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}
