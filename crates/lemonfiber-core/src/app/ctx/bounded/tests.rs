use std::cell::Cell;
use std::future::{pending, ready};
use std::time::Duration;

use lemonfiber_fixtures::ports::Following;

use crate::app::Ctx;
use crate::patience::RESTART;
use crate::test_support::a_context;

const MINUTE: Duration = Duration::from_secs(60);

fn a_run() -> Ctx {
    a_context().clock(Following::started()).build()
}

async fn passed<T>(wait: impl std::future::Future<Output = T>) -> (T, Duration) {
    let began = tokio::time::Instant::now();
    let came_to = wait.await;
    (came_to, began.elapsed())
}

/// An act within an act ends with the one around it, and one that is given less ends by itself.
#[tokio::test(start_paused = true)]
async fn a_bound_within_a_bound_ends_no_later_than_it() {
    let outer = a_run().bounded(MINUTE);
    tokio::time::sleep(Duration::from_secs(20)).await;

    let inner = outer.bounded(MINUTE);
    assert_eq!(
        (inner.whole(), inner.left()),
        (MINUTE, Duration::from_secs(40))
    );

    let shorter = outer.bounded(Duration::from_secs(10));
    assert_eq!(shorter.left(), Duration::from_secs(10));

    tokio::time::sleep(MINUTE).await;
    assert_eq!(outer.left(), Duration::ZERO);
}

/// A run held to no bound has the patience of a start that begins now.
#[tokio::test(start_paused = true)]
async fn a_run_held_to_no_bound_has_a_starts_patience_from_now() {
    let ctx = a_run().with_patience(MINUTE);
    tokio::time::sleep(MINUTE).await;
    assert_eq!((ctx.whole(), ctx.left()), (MINUTE, MINUTE));
}

/// Waits one after another end by the end of the one bound, an ask that is never answered
/// included, and one that begins after it still looks once.
#[tokio::test(start_paused = true)]
async fn waits_one_after_another_end_within_one_bound() {
    let ctx = a_run().bounded(MINUTE);
    let asked = Cell::new(0);
    let no = || {
        asked.set(asked.get() + 1);
        ready(false)
    };

    let (came_to, took) = passed(async {
        let first = ctx.until(RESTART, None, no, |yes| *yes).await;
        let never = ctx.until(RESTART, Some(false), pending::<bool>, |yes| *yes);
        (first, never.await)
    })
    .await;

    assert_eq!(came_to, (Some(false), Some(false)));
    assert_eq!(took, MINUTE);

    let before = asked.get();
    let (late, took) = passed(ctx.until(RESTART, None, no, |yes| *yes)).await;
    assert_eq!(
        (late, asked.get() - before, took),
        (Some(false), 1, Duration::ZERO)
    );
}

/// An ask that is not answered ends with the bound, with what was answered before it.
#[tokio::test(start_paused = true)]
async fn an_ask_that_is_never_answered_ends_with_the_bound() {
    let ctx = a_run().bounded(MINUTE);
    let (came_to, took) =
        passed(ctx.until(RESTART, Some(1), pending::<i32>, |one| *one == 2)).await;
    assert_eq!((came_to, took), (Some(1), MINUTE));

    let (came_to, _) = passed(ctx.until(RESTART, None, pending::<i32>, |one| *one == 2)).await;
    assert_eq!(came_to, None);
}

/// Held to no bound, a wait has the whole patience it is given, and ends at the first answer
/// that will do.
#[tokio::test(start_paused = true)]
async fn a_wait_held_to_no_bound_has_the_patience_it_is_given() {
    let ctx = a_run().with_patience(Duration::ZERO);
    let (_, took) = passed(ctx.until(RESTART, Some(false), || ready(false), |yes| *yes)).await;
    assert_eq!(took, RESTART.longest());

    let (came_to, took) = passed(ctx.until(RESTART, None, || ready(true), |yes| *yes)).await;
    assert_eq!((came_to, took), (Some(true), Duration::ZERO));
}
