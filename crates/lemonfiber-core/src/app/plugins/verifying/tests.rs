use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::support::{spoke, Recording};
use tokio::time::Instant;

use super::{locked_out, looked, verified};
use crate::doctor::Verdict;
use crate::ports::service::{LockStanding, LockedOut, LockedOuts};
use crate::test_support::guards::{with_decline, Decline, GATE};
use crate::test_support::Holds as _;

/// 2026-12-29T00:00:00Z, in seconds since the Unix epoch.
const AT: u64 = 1_798_502_400;

/// How long a stood-in decline service takes to look again.
const LOOKS_AGAIN: Duration = Duration::from_mins(1);

/// The media server not looked at since [`AT`], `locks` recorded.
fn unlooked(locks: Vec<LockedOut>) -> LockedOuts {
    LockedOuts {
        locks,
        unlooked_since: Some(AT),
        ..LockedOuts::default()
    }
}

/// The name of each check held against a plugin put on beside `decline`, and how long that
/// took. The check of locked accounts was `wrong` already before it, or found nothing then.
async fn held_against(decline: &Arc<Decline>, wrong: bool) -> (Option<Vec<String>>, Duration) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("verifying");
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::unguarded_embedded())
        .runner(Arc::new(Recording::answering(Ok(spoke("")))))
        .build();
    ctx.settings.stack_dir = Some(scratch.to_path_buf());
    ctx.settings.env_file = Some(scratch.join(".env"));
    let ctx = with_decline(ctx, decline).holding(scratch);
    let read = looked(&ctx).await.ok().zip(GATE.installed());
    let began = Instant::now();
    let Some(((stack, mut before), would)) = read else {
        return (None, began.elapsed());
    };
    before.retain(|one| wrong || !one.check.starts_with(locked_out::CHECK));
    let is_raised = before
        .iter()
        .any(|one| one.check == locked_out::CHECK && matches!(one.verdict, Verdict::Warn(_)));
    assert_eq!(is_raised, wrong);
    let checked = verified(&ctx, (&stack, &before), &would).await;
    let broke = checked.broke.into_iter().map(|one| one.now.check);
    (Some(broke.collect()), began.elapsed())
}

/// The check of locked accounts alone, held against the plugin.
fn counted() -> Option<Vec<String>> {
    Some(vec![locked_out::CHECK.to_owned()])
}

#[tokio::test(start_paused = true)]
async fn a_look_made_while_the_media_server_was_stopped_is_waited_out() {
    let decline = Arc::new(Decline::default().locking(unlooked(Vec::new())));

    let ((broke, _), ()) = tokio::join!(held_against(&decline, false), async {
        tokio::time::sleep(LOOKS_AGAIN).await;
        decline.now_locking(LockedOuts::default());
    });

    assert_eq!(broke, Some(Vec::new()));
}

#[tokio::test(start_paused = true)]
async fn a_media_server_that_is_never_looked_at_again_counts() {
    let decline = Arc::new(Decline::default().locking(unlooked(Vec::new())));

    let (broke, took) = held_against(&decline, false).await;

    assert_eq!(broke, counted());
    assert!(took > LOOKS_AGAIN);
}

#[tokio::test(start_paused = true)]
async fn a_decline_service_that_stays_silent_counts() {
    let decline = Arc::new(Decline::default().refusing(&["locks"]));

    let (broke, took) = held_against(&decline, false).await;

    assert_eq!(broke, counted());
    assert!(took > LOOKS_AGAIN);
}

#[tokio::test(start_paused = true)]
async fn an_account_that_is_locked_counts_without_a_wait() {
    let locked = LockedOut {
        account: "a7f3".to_owned(),
        name: None,
        administrator: false,
        at: AT,
        until: u64::MAX,
        standing: LockStanding::Held,
        aside: None,
        refused_since: None,
    };
    let decline = Arc::new(Decline::default().locking(unlooked(vec![locked])));

    let (broke, took) = held_against(&decline, false).await;

    let account = format!("{}.a7f3", locked_out::CHECK);
    assert!(broke.is_some_and(|broke| broke.contains(&account)));
    assert!(took < LOOKS_AGAIN);
}

#[tokio::test(start_paused = true)]
async fn what_was_wrong_before_is_neither_waited_on_nor_counted() {
    let decline = Arc::new(Decline::default().locking(unlooked(Vec::new())));

    let (broke, took) = held_against(&decline, true).await;

    assert_eq!(broke, Some(Vec::new()));
    assert!(took < LOOKS_AGAIN);
}
