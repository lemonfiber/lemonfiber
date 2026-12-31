use std::collections::BTreeMap;

use lemonfiber_fixtures::gating::Decline;

use super::{asked, closed, reissue, same_account, Against, Asked, Closed, Stands};
use crate::instant::Instant;
use crate::ports::service::{
    Access, HoldAside, LockStanding, LockUntold, LockedOut, LockedOuts, Member,
};

/// 2026-12-29T00:00:00Z, in seconds since the Unix epoch.
const AT: u64 = 1_798_502_400;

/// How long a lock holds, in seconds.
const HELD: u64 = 15 * 60;

fn lock(account: &str, at: u64, standing: LockStanding) -> LockedOut {
    LockedOut {
        account: account.to_owned(),
        name: Some(format!("{account}-name")),
        administrator: false,
        at,
        until: at + HELD,
        standing,
        aside: Some(HoldAside {
            provider: "a-provider-set-aside".to_owned(),
            allowed: 5,
        }),
        refused_since: None,
    }
}

const fn untold(why: LockUntold) -> LockStanding {
    LockStanding::NotTold { why }
}

fn account(id: &str, disabled: bool) -> Member {
    Member {
        id: id.to_owned(),
        access: Access {
            disabled,
            ..Access::default()
        },
        ..Member::default()
    }
}

/// How `lock` stands `after` seconds against `accounts` and a reset of `ana` at `reset`.
fn stands(
    lock: &LockedOut,
    after: u64,
    accounts: Option<&[Member]>,
    reset: Option<u64>,
) -> Option<Stands> {
    let resets: BTreeMap<String, Instant> = reset
        .map(|at| ("ana".to_owned(), Instant::from_seconds(at)))
        .into_iter()
        .collect();
    let against = Against {
        accounts,
        resets: &resets,
        now: Instant::from_seconds(AT + after),
    };
    closed(std::slice::from_ref(lock), &against)
        .first()
        .map(|one| one.stands)
}

#[test]
fn a_held_account_is_left_closed_only_well_past_its_time() {
    let held = lock("ana", AT, LockStanding::Held);
    let on = [account("ana", false)];

    assert_eq!(stands(&held, 1, Some(&on), None), Some(Stands::Held));
    assert_eq!(
        stands(&held, HELD + 60, Some(&on), None),
        Some(Stands::Held)
    );
    assert_eq!(
        stands(&held, HELD + 61, Some(&on), None),
        Some(Stands::LeftClosed)
    );
    assert_eq!(stands(&held, 1, Some(&[]), None), None);
}

/// A held account is on, so one that is off was switched off meanwhile and opens at no time.
#[test]
fn a_held_account_that_is_off_is_not_said_to_open_by_itself() {
    let held = lock("ana", AT, LockStanding::Held);

    assert_eq!(
        stands(&held, 1, Some(&[account("ana", true)]), None),
        Some(Stands::SwitchedOff)
    );
    assert_eq!(stands(&held, 1, None, None), Some(Stands::Held));
}

#[test]
fn an_account_switched_off_is_said_only_while_it_is_off() {
    for (standing, said) in [
        (LockStanding::LeftOff, Stands::SwitchedOff),
        (untold(LockUntold::Late), Stands::NotTold(LockUntold::Late)),
    ] {
        let lock = lock("ana", AT, standing);
        assert_eq!(
            stands(&lock, 1, Some(&[account("ana", true)]), None),
            Some(said)
        );
        assert_eq!(stands(&lock, 1, Some(&[account("ana", false)]), None), None);
        assert_eq!(stands(&lock, 1, None, None), Some(said));
    }
}

#[test]
fn an_account_nothing_explains_is_said_until_it_is_given_a_new_way_in() {
    let shut = lock("ana", AT, untold(LockUntold::Unrecorded));
    let on = [account("ana", false)];
    let said = Some(Stands::NotTold(LockUntold::Unrecorded));

    assert_eq!(stands(&shut, 1, Some(&on), None), said);
    assert_eq!(stands(&shut, 1, Some(&on), Some(AT - 1)), said);
    assert_eq!(stands(&shut, 1, Some(&on), Some(AT)), None);
    assert_eq!(stands(&shut, 1, Some(&[]), None), None);
}

#[test]
fn only_the_newest_lock_of_an_account_counts_and_an_administrator_comes_first() {
    let mut runs_it = lock("bo", AT, LockStanding::Held);
    runs_it.administrator = true;
    let locks = [
        lock("a-na", AT, LockStanding::Held),
        lock("ANA", AT + 9, LockStanding::Lifted),
        lock("cy", AT + 9, LockStanding::Held),
        lock("cy", AT, LockStanding::Lifted),
        runs_it,
    ];
    let resets = BTreeMap::new();
    let against = Against {
        accounts: None,
        resets: &resets,
        now: Instant::from_seconds(AT + 10),
    };

    let named: Vec<(&str, u64)> = closed(&locks, &against)
        .iter()
        .map(|one| (one.lock.account.as_str(), one.lock.at))
        .collect();

    assert_eq!(named, vec![("bo", AT), ("cy", AT + 9)]);
}

#[test]
fn one_account_is_one_account_with_dashes_and_in_capitals() {
    assert!(same_account("0A1B-2c3d", "0a1b2c3d"));
    assert!(!same_account("0a1b2c3d", "0a1b2c3e"));
}

/// What `lock` standing as `stands` is said as, holding each of `words`.
fn says(lock: &LockedOut, stands: Stands, words: &[&str]) {
    let said = Closed { lock, stands }.dated();
    for word in words {
        assert!(said.contains(word), "{word}: {said}");
    }
    assert!(!said.contains('`'), "{said}");
    assert!(!said.contains("a-provider-set-aside"), "{said}");
}

#[test]
fn each_way_an_account_is_closed_is_said_with_what_can_be_done() {
    let plain = lock("ana", AT, LockStanding::Held);
    let mut refused = plain.clone();
    refused.refused_since = Some(AT + 60);
    let mut nameless = plain.clone();
    nameless.name = None;

    says(
        &plain,
        Stands::Held,
        &[
            "ana-name's account",
            "until 2026-12-29",
            "signed in go on",
            "lemonfiber reissue ana-name ",
        ],
    );
    says(
        &nameless,
        Stands::Held,
        &["ana's account", "lemonfiber reissue ana "],
    );
    says(
        &plain,
        Stands::LeftClosed,
        &["still closed. ", "lemonfiber reissue"],
    );
    says(
        &refused,
        Stands::LeftClosed,
        &[
            "still closed, as the media server has refused",
            "since 2026-12-29",
        ],
    );
    says(
        &plain,
        Stands::SwitchedOff,
        &["somebody switched it off", "stays off. lemonfiber reissue"],
    );
    says(
        &plain,
        Stands::NotTold(LockUntold::Unrecorded),
        &[
            "no password opens",
            "nothing records why",
            "lemonfiber reissue",
        ],
    );
    says(
        &plain,
        Stands::NotTold(LockUntold::Unfinished),
        &[
            "to sign out every device",
            "was cut off",
            "so it stays off. lemonfiber reissue",
        ],
    );
}

/// The words beside the fields hold no moment, whichever way the account is closed.
#[test]
fn no_moment_is_in_the_words_a_surface_shows_beside_the_fields() {
    let mut refused = lock("ana", AT, LockStanding::Held);
    refused.refused_since = Some(AT + 60);
    for stands in [
        Stands::Held,
        Stands::LeftClosed,
        Stands::SwitchedOff,
        Stands::NotTold(LockUntold::Late),
        Stands::NotTold(LockUntold::Unrecorded),
        Stands::NotTold(LockUntold::Unfinished),
    ] {
        let one = Closed {
            lock: &refused,
            stands,
        };
        let said = one.said();
        assert!(!said.contains("UTC") && !said.contains("2026"), "{said}");
        assert!(!said.contains("  ") && !said.contains(" ."), "{said}");
    }
}

#[test]
fn why_it_could_not_be_told_who_closed_an_account_is_said() {
    let plain = lock("ana", AT, LockStanding::Held);
    for (why, word) in [
        (LockUntold::Late, "too long after"),
        (LockUntold::Ahead, "later than now"),
        (LockUntold::Uncounted, "do not explain it"),
        (LockUntold::Unread, "its invitation"),
        (LockUntold::Refused, "would not let"),
    ] {
        says(
            &plain,
            Stands::NotTold(why),
            &["could not tell", word, "on at the media server"],
        );
    }
    assert_eq!(super::untold(LockUntold::Unrecorded), "nothing records it");
    assert_eq!(
        super::untold(LockUntold::Unfinished),
        "lemonfiber did and was cut off"
    );
}

#[test]
fn a_name_is_put_into_a_command_as_the_one_word_it_is() {
    assert_eq!(reissue("ana"), "lemonfiber reissue ana");
    assert_eq!(
        reissue("ana; rm -rf $HOME"),
        "lemonfiber reissue 'ana; rm -rf $HOME'"
    );
    assert_eq!(reissue(""), "lemonfiber reissue \"\"");
}

#[tokio::test]
async fn a_service_that_does_not_answer_is_told_apart_from_one_with_nothing_to_look_for() {
    let locks = LockedOuts {
        unlooked_since: Some(AT),
        ..LockedOuts::default()
    };

    assert_eq!(asked(&Decline::default()).await, Asked::NotNeeded);
    assert_eq!(
        asked(&Decline::default().refusing(&["locks"])).await,
        Asked::Unanswered
    );
    assert_eq!(
        asked(&Decline::default().locking(locks.clone())).await,
        Asked::Read(locks)
    );
}
