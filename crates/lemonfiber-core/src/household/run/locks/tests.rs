use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lemonfiber_fixtures::scratch::Scratch;

use super::gathered;
use crate::app::Ctx;
use crate::model::{LockedHow, MemberEntry};
use crate::ports::service::{HoldAside, LockStanding, LockUntold, LockedOut, LockedOuts, Member};
use crate::test_support::a_context;
use crate::test_support::guards::{with_decline, Decline};

/// A stack of its own whose decline service is `decline`, where it runs one.
fn a_house(decline: Option<Decline>) -> Ctx {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let made = MADE.fetch_add(1, Ordering::SeqCst);
    let scratch = Scratch::new(&format!("household-locks-{made}"));
    let env = scratch.join(".env");
    let mut context = a_context().holding(scratch).build();
    context.settings.env_file = Some(env);
    match decline {
        Some(decline) => with_decline(context, &Arc::new(decline)),
        None => context,
    }
}

/// Ana's lock at `ctx`'s now, standing as `standing`.
fn locked(ctx: &Ctx, standing: LockStanding) -> LockedOut {
    let at = ctx.stamp().seconds();
    LockedOut {
        account: "A7-f3".to_owned(),
        name: Some("ana".to_owned()),
        administrator: false,
        at,
        until: at + 900,
        standing,
        aside: Some(HoldAside {
            provider: "a-provider-set-aside".to_owned(),
            allowed: 77_431,
        }),
        refused_since: None,
    }
}

fn ana(disabled: bool) -> Member {
    let mut ana = crate::test_support::media::member("a7f3", "ana", true);
    ana.access.disabled = disabled;
    ana
}

/// What a house whose decline service answers `locks` says of `accounts`.
async fn said(
    locks: LockedOuts,
    accounts: &[Member],
) -> (BTreeMap<String, MemberEntry>, Vec<String>) {
    let ctx = a_house(Some(Decline::default().locking(locks)));
    let (mut entries, mut noted) = (BTreeMap::new(), Vec::new());
    gathered(&ctx, accounts, &mut entries, &mut noted).await;
    (entries, noted)
}

#[tokio::test]
async fn each_lock_is_put_on_the_account_it_is_on_and_on_no_other() {
    let ctx = a_house(None);
    for (standing, disabled, how) in [
        (LockStanding::Held, false, LockedHow::Held),
        (LockStanding::LeftOff, true, LockedHow::LeftOff),
        (
            LockStanding::NotTold {
                why: LockUntold::Late,
            },
            true,
            LockedHow::NotTold,
        ),
    ] {
        let locks = LockedOuts {
            locks: vec![locked(&ctx, standing)],
            ..LockedOuts::default()
        };
        let bo = crate::test_support::media::member("b8e4", "bo", true);

        let (entries, noted) = said(locks, &[ana(disabled), bo]).await;

        let on: Vec<(&str, Option<LockedHow>)> = entries
            .iter()
            .map(|(id, entry)| {
                let how = entry.locked.as_ref().map(|locked| locked.standing);
                (id.as_str(), how)
            })
            .collect();
        assert_eq!(on, vec![("a7f3", Some(how))]);
        assert!(noted.is_empty(), "{noted:?}");
    }
}

/// A media server that lifts its own locks: an account left off there is shown as that for as long
/// as the service answers it, and nothing of it is left afterwards.
#[tokio::test]
async fn an_account_left_off_where_no_locks_are_looked_for_is_shown_until_it_is_on() {
    let decline = Arc::new(Decline::default());
    let ctx = with_decline(a_house(None), &decline);
    let unfinished = LockStanding::NotTold {
        why: LockUntold::Unfinished,
    };
    let left = LockedOuts {
        locks: vec![locked(&ctx, unfinished)],
        ..LockedOuts::default()
    };
    for (locks, off, shown) in [
        (None, false, None),
        (Some(left.clone()), true, Some(LockedHow::NotTold)),
        (Some(left), false, None),
        (None, false, None),
    ] {
        match locks {
            Some(locks) => decline.now_locking(locks),
            None => decline.now_lifting_its_own(),
        }
        let (mut entries, mut noted) = (BTreeMap::new(), Vec::new());

        gathered(&ctx, &[ana(off)], &mut entries, &mut noted).await;

        let how = entries
            .get("a7f3")
            .and_then(|entry: &MemberEntry| entry.locked.as_ref())
            .map(|locked| locked.standing);
        assert_eq!(how, shown);
        assert!(noted.is_empty(), "{noted:?}");
    }
}

/// What a hold set aside is the media server's own business: neither the provider nor the
/// number reaches anybody through what the listing says.
#[tokio::test]
async fn nothing_a_hold_set_aside_is_in_what_is_said() {
    let ctx = a_house(None);
    let locks = LockedOuts {
        locks: vec![locked(&ctx, LockStanding::Held)],
        ..LockedOuts::default()
    };

    let (entries, _) = said(locks, &[ana(false)]).await;

    let written = serde_json::to_string(&entries).unwrap_or_default();
    assert!(written.contains("was locked"), "{written}");
    assert!(
        !written.contains("a-provider-set-aside") && !written.contains("77431"),
        "{written}"
    );
}

#[tokio::test]
async fn a_time_nobody_could_look_for_locks_is_said() {
    let locks = LockedOuts {
        unlooked_since: Some(1_798_502_400),
        ..LockedOuts::default()
    };

    let (entries, noted) = said(locks, &[ana(false)]).await;

    assert!(entries.is_empty());
    assert_eq!(noted.len(), 1);
    assert!(noted.iter().all(|one| one.contains("since 2026-12-29")));
}

#[tokio::test]
async fn a_service_that_does_not_answer_is_said_and_one_there_is_no_need_of_is_not() {
    for (house, told) in [
        (a_house(Some(Decline::default().refusing(&["locks"]))), 1),
        (a_house(Some(Decline::default())), 0),
        (
            Ctx {
                stack: crate::test_support::unguarded_embedded(),
                ..a_house(None)
            },
            0,
        ),
        (
            Ctx {
                stack: crate::test_support::nowhere(),
                ..a_house(None)
            },
            0,
        ),
    ] {
        let (mut entries, mut noted) = (BTreeMap::new(), Vec::new());
        gathered(&house, &[ana(false)], &mut entries, &mut noted).await;
        assert!(entries.is_empty());
        assert_eq!(noted.len(), told, "{noted:?}");
    }
}
