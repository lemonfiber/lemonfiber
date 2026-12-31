use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_fixtures::gating::Decline;
use lemonfiber_fixtures::household::Recognising;
use lemonfiber_fixtures::upstream::Upstream;

use super::{Locked, LockedOutCheck, Service, CHECK};
use crate::doctor::{Category, Check, Finding, Mend, Verdict};
use crate::error::codes::lockout::{GUESSED_AT, LEFT_CLOSED, LOCKED, STAYS_CLOSED, UNLOOKED};
use crate::error::Code;
use crate::instant::Instant;
use crate::ports::service::{
    Declining, HoldAside, Household, LockStanding, LockUntold, LockedOut, LockedOuts, UnreadLock,
};
use crate::repair::{Attempt, Repair};

/// 2026-12-29T00:00:00Z, in seconds since the Unix epoch.
const AT: u64 = 1_798_502_400;

/// How long a lock holds, in seconds.
const HELD: u64 = 15 * 60;

/// A decline service that answers once it was started as often as it needs.
struct Stood {
    decline: Arc<Decline>,
    answering: AtomicBool,
    starts: AtomicUsize,
    /// Whether starting it again brings it back, nothing where it does not start at all.
    comes_back: Option<bool>,
}

#[async_trait]
impl Service for Stood {
    async fn reached(&self) -> Option<Arc<dyn Declining>> {
        self.answering
            .load(Ordering::SeqCst)
            .then(|| Arc::clone(&self.decline) as Arc<dyn Declining>)
    }

    async fn started_again(&self) -> Result<(), String> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        let back = self.comes_back.ok_or("no such image")?;
        self.answering.store(back, Ordering::SeqCst);
        Ok(())
    }
}

/// A service answering `locks`, or that does not answer until it was started again, which
/// `comes_back` says the end of.
fn stood(locks: LockedOuts, answering: bool, comes_back: Option<bool>) -> Arc<Stood> {
    Arc::new(Stood {
        decline: Arc::new(Decline::default().locking(locks)),
        answering: AtomicBool::new(answering),
        starts: AtomicUsize::new(0),
        comes_back,
    })
}

/// A check of `service` and `household`, `after` seconds past [`AT`].
fn checking(
    service: &Arc<Stood>,
    household: Option<Arc<dyn Household>>,
    after: u64,
) -> LockedOutCheck {
    LockedOutCheck::new(Some(Locked {
        id: "decline".to_owned(),
        service: Arc::clone(service) as Arc<dyn Service>,
        made: true,
        server: Some("jellyfin".to_owned()),
        household,
        resets: BTreeMap::new(),
        now: Instant::from_seconds(AT + after),
    }))
}

/// A service the engine holds no container of was never started here, so nothing is offered to
/// start it again.
#[tokio::test]
async fn a_service_with_no_container_is_skipped_and_not_started() {
    let service = stood(LockedOuts::default(), false, Some(true));
    let mut check = checking(&service, None, 0);
    if let Some(asked) = check.asked.as_mut() {
        asked.made = false;
    }

    let found = check.run().await;

    assert!(matches!(
        found.as_slice(),
        [one] if matches!(one.verdict, Verdict::Skipped { .. })
    ));
    assert!(check.repairs(&found).is_empty());
}

fn lock(account: &str, at: u64, standing: LockStanding) -> LockedOut {
    LockedOut {
        account: account.to_owned(),
        name: Some("ana".to_owned()),
        administrator: false,
        at,
        until: at + HELD,
        standing,
        aside: Some(HoldAside {
            provider: "own".to_owned(),
            allowed: 5,
        }),
        refused_since: None,
    }
}

fn these(locks: Vec<LockedOut>) -> LockedOuts {
    LockedOuts {
        locks,
        ..LockedOuts::default()
    }
}

/// The account `account`, switched off at `at` to end its sessions and not switched on again.
fn unfinished(account: &str, at: u64) -> LockedOut {
    let mut left = lock(
        account,
        at,
        LockStanding::NotTold {
            why: LockUntold::Unfinished,
        },
    );
    left.until = at;
    left.aside = None;
    left
}

fn ana_held() -> LockedOut {
    lock("a7f3", AT, LockStanding::Held)
}

/// The code each finding carries, by the name it is reported under, none for one that is no
/// trouble.
fn codes(found: &[Finding]) -> Vec<(&str, Option<Code>)> {
    found
        .iter()
        .map(|one| {
            let code = match &one.verdict {
                Verdict::Warn(problem) | Verdict::Fail(problem) => Some(problem.code),
                _ => None,
            };
            (one.check.as_str(), code)
        })
        .collect()
}

/// What a check of `locks` finds `after` seconds past [`AT`].
async fn found(locks: LockedOuts, after: u64) -> Vec<Finding> {
    checking(&stood(locks, true, None), None, after).run().await
}

#[tokio::test]
async fn a_stack_with_nothing_to_look_for_locks_is_skipped() {
    let none = LockedOutCheck::new(None);
    let lifts_its_own = Arc::new(Stood {
        decline: Arc::new(Decline::default()),
        answering: AtomicBool::new(true),
        starts: AtomicUsize::new(0),
        comes_back: None,
    });
    let not_needed = checking(&lifts_its_own, None, 0);

    for (check, service) in [(&none, None), (&not_needed, Some("decline"))] {
        let found = check.run().await;
        assert_eq!(found.len(), 1);
        assert!(found
            .iter()
            .all(|one| one.check == CHECK && matches!(one.verdict, Verdict::Skipped { .. })));
        assert_eq!(
            found.first().and_then(|one| one.service.as_deref()),
            service
        );
        assert_eq!(check.repairs(&found), Vec::new());
        assert_eq!(check.category(), Category::Services);
        assert_eq!(
            check.reports().map(|one| (one.check, one.service)),
            Some((CHECK.to_owned(), service.map(str::to_owned)))
        );
    }
    assert!(none.writes_to(&naming(CHECK)).is_empty());
}

#[tokio::test]
async fn nobody_locked_out_is_a_pass_and_offers_nothing() {
    let service = stood(LockedOuts::default(), true, None);
    let household: Arc<dyn Household> = Arc::new(Upstream::default());
    let check = checking(&service, Some(household), 0);

    let found = check.run().await;

    assert!(matches!(
        found.as_slice(),
        [Finding {
            verdict: Verdict::Pass { note: Some(_) },
            ..
        }]
    ));
    assert_eq!(check.repairs(&found), Vec::new());
    assert!(check.mender().is_some());
}

#[tokio::test]
async fn each_way_an_account_is_closed_is_found_under_its_own_code() {
    let mut bare = lock("bare", AT, LockStanding::Held);
    bare.aside = None;
    let locks = these(vec![
        ana_held(),
        lock("off", AT, LockStanding::LeftOff),
        lock(
            "late",
            AT,
            LockStanding::NotTold {
                why: LockUntold::Late,
            },
        ),
        lock(
            "shut",
            AT,
            LockStanding::NotTold {
                why: LockUntold::Unrecorded,
            },
        ),
        bare,
    ]);

    let early = found(locks.clone(), 1).await;
    let past = found(locks, HELD + 61).await;

    assert_eq!(
        codes(&early),
        vec![
            ("services.locked-out.a7f3", Some(LOCKED)),
            ("services.locked-out.off", None),
            ("services.locked-out.late", Some(STAYS_CLOSED)),
            ("services.locked-out.shut", Some(STAYS_CLOSED)),
            ("services.locked-out.bare", Some(LOCKED)),
        ]
    );
    assert_eq!(
        codes(&past)
            .into_iter()
            .filter(|(_, code)| *code == Some(LEFT_CLOSED))
            .map(|(check, _)| check)
            .collect::<Vec<_>>(),
        vec!["services.locked-out.a7f3", "services.locked-out.bare"]
    );
}

#[tokio::test]
async fn an_account_locked_three_times_within_a_day_may_be_guessed_at() {
    let hours = |hours: u64| AT + hours * 3_600;
    let fell = |account: &str, at: u64| lock(account, at, LockStanding::Lifted);
    let often = these(vec![
        fell("a7f3", hours(0)),
        fell("a7f3", hours(1)),
        fell("a7f3", hours(2)),
        fell("a7f3", hours(3)),
        fell("b8e4", hours(0)),
        fell("b8e4", hours(12)),
        fell("b8e4", hours(24)),
        lock(
            "b8e4",
            hours(12),
            LockStanding::NotTold {
                why: LockUntold::Unrecorded,
            },
        ),
        unfinished("c9f5", hours(0)),
        unfinished("c9f5", hours(1)),
        unfinished("c9f5", hours(2)),
    ]);

    let found = found(often, 0).await;

    assert_eq!(
        codes(&found)
            .into_iter()
            .filter(|(_, code)| *code == Some(GUESSED_AT))
            .collect::<Vec<_>>(),
        vec![("services.locked-out.a7f3.often", Some(GUESSED_AT))]
    );
    assert!(found.iter().any(|one| matches!(
        &one.verdict,
        Verdict::Warn(problem) if problem.summary.contains("4 times within a day")
            && problem.summary.contains("03:00:00")
    )));
}

#[tokio::test]
async fn a_time_nobody_could_look_and_an_entry_nobody_could_read_are_both_said() {
    let entry = |met| UnreadLock {
        number: Some(met),
        met,
    };
    for (locks, words) in [
        (
            LockedOuts {
                unlooked_since: Some(AT),
                ..LockedOuts::default()
            },
            vec!["nobody could look", "stays off until"],
        ),
        (
            LockedOuts {
                unread: vec![entry(AT), entry(AT + 60)],
                ..LockedOuts::default()
            },
            vec!["could not be read", "00:01:00"],
        ),
        (
            LockedOuts {
                unlooked_since: Some(AT),
                unread: vec![entry(AT)],
                ..LockedOuts::default()
            },
            vec!["nobody could look", "could not be read"],
        ),
    ] {
        let found = found(locks, 0).await;
        assert_eq!(codes(&found), vec![(CHECK, Some(UNLOOKED))]);
        assert!(found.iter().all(|one| matches!(
            &one.verdict,
            Verdict::Warn(problem) if words.iter().all(|word| problem.summary.contains(word))
        )));
    }
}

fn naming(check: &str) -> Repair {
    Repair {
        check: check.to_owned(),
        does: String::new(),
        effects: Vec::new(),
        reversible: false,
    }
}

fn stopped_with(attempt: &Attempt, words: &str) -> bool {
    matches!(attempt, Attempt::Stopped { leaving } if leaving.contains(words))
}

/// An account left closed past its time is opened with what its hold set aside, and the repair
/// is done once the service has seen it.
#[tokio::test(start_paused = true)]
async fn an_account_left_closed_is_opened_with_what_was_set_aside() {
    let service = stood(these(vec![ana_held()]), true, None);
    let server = Arc::new(Upstream::default());
    let check = checking(&service, Some(server.clone()), HELD + 61);
    let found = check.run().await;
    let offered = check.repairs(&found);
    let decline = Arc::clone(&service.decline);
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        decline.now_locking(these(vec![lock("a7f3", AT, LockStanding::Lifted)]));
    });

    assert_eq!(offered.len(), 1);
    for repair in &offered {
        assert_eq!(repair.check, "services.locked-out.a7f3");
        assert!(!repair.does.contains("own ") && !repair.reversible);
        assert_eq!(check.writes_to(repair), vec!["jellyfin".to_owned()]);
        assert_eq!(check.mend(repair).await, Attempt::carried());
    }
    assert!(server.told().contains(&"unhold a7f3 own 5".to_owned()));
}

#[tokio::test(start_paused = true)]
async fn an_account_the_service_has_not_seen_opened_is_said_as_that() {
    let service = stood(these(vec![ana_held()]), true, None);
    let check = checking(&service, Some(Arc::new(Upstream::default())), HELD + 61);
    check.run().await;

    let attempt = check.mend(&naming("services.locked-out.a7f3")).await;

    assert!(
        stopped_with(&attempt, "has not seen that yet"),
        "{attempt:?}"
    );
}

/// A media server that lifts its own locks has nothing to tell, until an account there was left
/// off. That one is named with what gives its person a way in, and nothing of it is left once it is
/// on again.
#[tokio::test]
async fn an_account_left_off_where_no_locks_are_looked_for_is_named_until_it_is_on() {
    let service = stood(LockedOuts::default(), true, None);
    service.decline.now_lifting_its_own();
    let skipped = |found: &[Finding]| {
        matches!(found, [one] if one.check == CHECK
            && matches!(one.verdict, Verdict::Skipped { .. }))
    };
    let before = checking(&service, None, 1).run().await;
    assert!(skipped(&before), "{before:?}");

    service
        .decline
        .now_locking(these(vec![unfinished("a7f3", AT)]));
    let check = checking(&service, None, 1);
    let found = check.run().await;
    assert_eq!(
        codes(&found),
        vec![("services.locked-out.a7f3", Some(STAYS_CLOSED))]
    );
    assert!(found.iter().any(|one| matches!(
        &one.verdict,
        Verdict::Warn(problem) if problem.summary.contains("lemonfiber reissue ana")
    )));
    assert_eq!(check.repairs(&found), Vec::new());

    service.decline.now_lifting_its_own();
    let after = checking(&service, None, 1).run().await;
    assert!(skipped(&after), "{after:?}");
}

/// Nothing opens an account somebody switched off, one nobody can say that of, or one whose
/// record says nothing of what was set aside: no repair is offered for any of them, and one
/// asked for by name writes nothing.
#[tokio::test]
async fn an_account_somebody_may_have_switched_off_is_never_opened() {
    let mut bare = ana_held();
    bare.aside = None;
    let closed_by_somebody = [
        lock("a7f3", AT, LockStanding::LeftOff),
        lock(
            "a7f3",
            AT,
            LockStanding::NotTold {
                why: LockUntold::Late,
            },
        ),
        lock(
            "a7f3",
            AT,
            LockStanding::NotTold {
                why: LockUntold::Unrecorded,
            },
        ),
        bare,
    ];
    for one in closed_by_somebody {
        let server = Arc::new(Upstream::default());
        let check = checking(
            &stood(these(vec![one.clone()]), true, None),
            Some(server.clone()),
            HELD + 61,
        );
        let found = check.run().await;

        assert_eq!(check.repairs(&found), Vec::new(), "{one:?}");
        let attempt = check.mend(&naming("services.locked-out.a7f3")).await;
        assert!(stopped_with(&attempt, "nothing was changed"), "{attempt:?}");
        assert!(
            !server.operations().contains(&"unhold".to_owned()),
            "{one:?}"
        );
    }
}

/// Somebody can switch the account off between the look and the repair: the record is read
/// again, and the account stays as they left it.
#[tokio::test]
async fn an_account_switched_off_since_it_was_looked_at_is_left_alone() {
    let changes: [(Option<LockedOuts>, &str); 3] = [
        (
            Some(these(vec![lock("a7f3", AT, LockStanding::LeftOff)])),
            "changed since",
        ),
        (
            Some(these(vec![lock("a7f3", AT + 30, LockStanding::Held)])),
            "changed since",
        ),
        (None, "no longer says"),
    ];
    for (since, words) in changes {
        let service = stood(these(vec![ana_held()]), true, None);
        let server = Arc::new(Upstream::default());
        let check = checking(&service, Some(server.clone()), HELD + 61);
        check.run().await;
        match since {
            Some(locks) => service.decline.now_locking(locks),
            None => service.answering.store(false, Ordering::SeqCst),
        }

        let attempt = check.mend(&naming("services.locked-out.a7f3")).await;

        assert!(stopped_with(&attempt, words), "{attempt:?}");
        assert!(!server.operations().contains(&"unhold".to_owned()));
    }
}

#[tokio::test]
async fn a_media_server_that_does_not_open_the_account_leaves_it_and_says_the_way_in() {
    let refusing: Arc<dyn Household> = Recognising::knowing("a7f3");
    for (household, words) in [
        (None, "could not be asked"),
        (Some(refusing), "lemonfiber reissue ana"),
    ] {
        let service = stood(these(vec![ana_held()]), true, None);
        let check = checking(&service, household, HELD + 61);
        let _ = check.wrong.set(vec![super::Wrong::LeftClosed(ana_held())]);

        let attempt = check.mend(&naming("services.locked-out.a7f3")).await;

        assert!(stopped_with(&attempt, words), "{attempt:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_silent_service_is_started_again_and_waited_on() {
    for (comes_back, words) in [
        (Some(true), None),
        (Some(false), Some("does not answer yet")),
        (None, Some("did not start")),
    ] {
        let service = stood(LockedOuts::default(), false, comes_back);
        let check = checking(&service, None, 0);
        let found = check.run().await;
        assert_eq!(codes(&found), vec![(CHECK, Some(UNLOOKED))]);
        let offered = check.repairs(&found);
        assert_eq!(offered.len(), 1);

        for repair in &offered {
            assert_eq!(check.writes_to(repair), vec!["decline".to_owned()]);
            let attempt = check.mend(repair).await;
            match words {
                None => assert_eq!(attempt, Attempt::carried()),
                Some(words) => assert!(stopped_with(&attempt, words), "{attempt:?}"),
            }
        }
        assert_eq!(service.starts.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn a_finding_that_is_no_trouble_any_more_is_offered_nothing() {
    let service = stood(these(vec![ana_held()]), true, None);
    let check = checking(&service, None, HELD + 61);
    let mut found = check.run().await;
    for finding in &mut found {
        finding.verdict = Verdict::Pass { note: None };
    }

    assert_eq!(check.repairs(&found), Vec::new());
}
