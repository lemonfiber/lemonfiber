use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_fixtures::household::Recognising;

use super::{waiting, Goes, Standing, ANSWERS_FOR};
use crate::app::admitting::AtHand;
use crate::app::Ctx;
use crate::ports::service::Household;

/// A household that counts how often it is opened.
struct Counted {
    opened: AtomicUsize,
    household: Arc<dyn Household>,
}

#[async_trait]
impl AtHand for Counted {
    async fn now(&self, _: &Ctx) -> Option<Arc<dyn Household>> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        Some(Arc::clone(&self.household))
    }

    fn vouches_for(&self, _: &Ctx, _: &str) -> bool {
        true
    }
}

/// A run whose household is `household`, and what counts its openings.
fn asking(household: Arc<Recognising>) -> (Ctx, Arc<Counted>) {
    let counted = Arc::new(Counted {
        opened: AtomicUsize::new(0),
        household,
    });
    let ctx = crate::test_support::a_context()
        .build()
        .with_household(Arc::clone(&counted) as Arc<dyn AtHand>);
    (ctx, counted)
}

#[tokio::test]
async fn a_notice_goes_out_only_to_an_account_that_stands_and_is_on() {
    let here = Recognising::knowing("ada");
    let left = Recognising::knowing("ada");
    left.withdraw();
    let off = Recognising::knowing("ada");
    off.switch_off();
    let dark = Recognising::knowing("ada");
    dark.go_dark();

    for (household, goes) in [
        (here, Goes::Out),
        (left, Goes::Nowhere),
        (off, Goes::Nowhere),
        (dark, Goes::Waits),
    ] {
        let (ctx, _) = asking(household);
        assert_eq!(Standing::default().of(&ctx, Some("ada")).await, goes);
    }
}

#[tokio::test]
async fn a_notice_to_nobody_in_particular_asks_nobody() {
    let (ctx, counted) = asking(Recognising::unreachable());

    assert_eq!(Standing::default().of(&ctx, None).await, Goes::Out);
    assert_eq!(counted.opened.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn everything_owed_at_once_is_one_question_and_a_later_round_asks_again() {
    let household = Recognising::knowing("ada");
    let (ctx, counted) = asking(Arc::clone(&household));
    let standing = Standing::default();

    let round = tokio::join!(
        standing.of(&ctx, Some("ada")),
        standing.of(&ctx, Some("bo")),
        standing.of(&ctx, Some("ada")),
    );
    assert_eq!(round, (Goes::Out, Goes::Nowhere, Goes::Out));
    assert_eq!(counted.opened.load(Ordering::SeqCst), 1);

    household.withdraw();
    tokio::time::advance(ANSWERS_FOR).await;
    assert_eq!(standing.of(&ctx, Some("ada")).await, Goes::Nowhere);
    assert_eq!(counted.opened.load(Ordering::SeqCst), 2);
}

#[test]
fn that_a_notice_waits_is_said_once_for_as_long_as_it_does() {
    let mut failures = Vec::new();

    waiting(&mut failures, 2, 10);
    waiting(&mut failures, 2, 20);

    assert_eq!(failures.iter().map(|one| one.at).collect::<Vec<_>>(), [10]);
}
