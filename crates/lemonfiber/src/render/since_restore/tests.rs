use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{AwaitedRestore, KeepsFirst, KeptFirst, SinceRestore, Unbacked};

use super::super::Lines;
use super::{foretold, leads_back, since};

/// The backup made first of what a restore replaced.
fn first() -> KeptFirst {
    KeptFirst {
        path: "/backups/first.tar.gz".to_owned(),
        bytes: 2048,
        is_protected: true,
        puts_back: "lemonfiber restore /backups/first.tar.gz".to_owned(),
    }
}

/// What `lines` say, on one line.
fn said(lines: &Lines) -> String {
    let text = lines.text();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn what_a_restore_does_first_is_said_before_it_begins() {
    let nothing = said(&foretold(None, None));
    assert!(nothing.contains("no backup is made first"), "{nothing}");
    let keeps = |protects: Option<&str>| {
        said(&foretold(
            Some(&KeepsFirst {
                bytes: 2048,
                protects: protects.map(str::to_owned),
            }),
            None,
        ))
    };
    let own = keeps(None);
    assert!(own.contains("is backed up first, about 2"), "{own}");
    assert!(own.contains("That backup is kept until"), "{own}");
    let earlier = keeps(Some("/backups/first.tar.gz"));
    let stays = "/backups/first.tar.gz stays the one that is kept";
    assert!(earlier.contains(stays), "{earlier}");
    let without = said(&foretold(
        None,
        Some(&Unbacked {
            why: "there is no room".to_owned(),
            loses: vec!["sonarr".to_owned(), "radarr".to_owned()],
            agreement: "5c3a1d20".to_owned(),
        }),
    ));
    for part in [
        "there is no room",
        "for good: sonarr, radarr.",
        "--without-backup 5c3a1d20.",
    ] {
        assert!(without.contains(part), "{part}: {without}");
    }
}

#[test]
fn what_leads_back_from_a_restore_is_said_and_so_is_that_nothing_does() {
    let back = said(&leads_back(Some(&first()), false));
    let way = "To put that back: lemonfiber restore /backups/first.tar.gz";
    assert!(back.contains(way), "{back}");
    let none = said(&leads_back(None, true));
    assert!(none.contains("so nothing leads back"), "{none}");
}

#[test]
fn what_was_restored_is_said_until_it_has_been_healthy() {
    assert_eq!(since(None).text(), "");
    let one = |kept_first| AwaitedRestore {
        restored_at: Instant::from_seconds(1_800_000_000),
        services: vec!["sonarr".to_owned()],
        kept_first,
    };
    let said = said(&since(Some(&SinceRestore {
        ordinary_again: vec!["/backups/old.tar.gz".to_owned()],
        awaiting: vec![one(Some(first())), one(None)],
    })));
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
