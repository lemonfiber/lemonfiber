//! What a member is owed goes out only while their account stands and is on.

use std::sync::Arc;

use lemonfiber_fixtures::household::Recognising;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::{delivered, forgotten, is_due, ready, untried};
use super::{backend, keeping, machine};
use crate::app::Ctx;
use crate::model::{ChosenBy, DeliveryOutcome};
use crate::notify::backends::{self, Backend};
use crate::notify::standing::UNASKED;
use crate::ports::service::Household;

/// A service the household may choose, on which `receivers` receive.
fn chosen(receivers: &[&str]) -> Backend {
    Backend {
        members: Some("ntfy".to_owned()),
        receivers: receivers.iter().map(|one| (*one).to_owned()).collect(),
        ..backend("house", ChosenBy::Operator)
    }
}

/// `ctx`, whose accounts are held by `household`.
fn held_by(ctx: &Ctx, household: Arc<Recognising>) -> Ctx {
    let household: Arc<dyn Household> = household;
    ctx.clone().with_household(Arc::new(household))
}

/// The one service as it is kept now.
fn house(ctx: &Ctx) -> Backend {
    let kept = backends::at(ctx).and_then(|path| backends::kept(&path).ok());
    let Some(house) = kept.and_then(|kept| kept.backends.into_iter().next()) else {
        unreachable!("the service this test kept can be read back");
    };
    house
}

#[tokio::test]
async fn somebody_gone_or_switched_off_is_told_nothing_and_whoever_stands_is() {
    let off = Recognising::knowing("ada");
    off.switch_off();
    let left = Recognising::knowing("ada");
    left.withdraw();
    for (name, household, sent) in [
        ("notify-stands", Recognising::knowing("ada"), 1),
        ("notify-switched-off", off, 0),
        ("notify-left-at-the-server", left, 0),
    ] {
        let http = Fake::always(Answer::reply(200, "{}"));
        let ctx = held_by(&machine(name, Arc::clone(&http)), household);
        let path = keeping(&ctx, &chosen(&["ada"]));

        ready(&ctx, "ada");
        delivered(&ctx, &path, "house").await;

        let posted = http
            .requests()
            .iter()
            .filter(|one| one.body.is_some())
            .count();
        assert_eq!(posted, sent, "{name}");
        assert!(house(&ctx).owed.is_empty(), "{name}");
        assert_eq!(house(&ctx).receivers, ["ada"], "{name}");
    }
}

/// A list put back by a restore may name somebody who left since.
#[tokio::test]
async fn a_list_that_names_somebody_who_left_tells_only_who_is_still_here() {
    let http = Fake::always(Answer::reply(200, "{}"));
    let ctx = machine("notify-old-list", Arc::clone(&http));
    let ctx = held_by(&ctx, Recognising::knowing("ada"));
    let path = keeping(&ctx, &chosen(&["bo", "ada"]));

    ready(&ctx, "bo");
    ready(&ctx, "ada");
    delivered(&ctx, &path, "house").await;

    let posted = http
        .requests()
        .iter()
        .filter(|one| one.body.is_some())
        .count();
    assert_eq!(posted, 1);
    assert!(house(&ctx).owed.is_empty());
}

#[tokio::test]
async fn what_is_owed_waits_and_says_so_while_the_household_cannot_be_asked() {
    let http = Fake::always(Answer::reply(200, "{}"));
    let ctx = machine("notify-household-dark", Arc::clone(&http));
    let ctx = held_by(&ctx, Recognising::unreachable());
    let path = keeping(&ctx, &chosen(&["ada"]));

    ready(&ctx, "ada");
    delivered(&ctx, &path, "house").await;

    let house = house(&ctx);
    assert!(http.requests().is_empty());
    assert_eq!(
        house.failures.first().map(|one| one.outcome.clone()),
        Some(DeliveryOutcome::Failed(UNASKED.to_owned()))
    );
    let waits = house.owed.first();
    assert_eq!(waits.map(|one| one.attempts), Some(0));
    let next = waits.and_then(|one| one.next).unwrap_or_default();
    assert!(!is_due(&house, next - 1) && is_due(&house, next));
    assert_eq!(untried(&path, u64::MAX), Ok(0));
}

#[tokio::test]
async fn somebody_removed_receives_on_nothing_and_whoever_stays_does() {
    let http = Fake::always(Answer::reply(200, "{}"));
    let ctx = machine("notify-forgotten", http);
    assert!(forgotten(&ctx, "ada"));
    assert!(backends::at(&ctx).is_some_and(|path| !path.exists()));
    let _ = keeping(&ctx, &chosen(&["ada", "bo"]));
    ready(&ctx, "ada");
    ready(&ctx, "bo");

    assert!(forgotten(&ctx, "ada"));
    assert!(forgotten(&ctx, "ada"));

    let house = house(&ctx);
    assert_eq!(house.receivers, ["bo"]);
    let to: Vec<Option<&str>> = house.owed.iter().map(|one| one.to.as_deref()).collect();
    assert_eq!(to, [Some("bo")]);
    let nowhere = crate::test_support::a_context().build();
    assert!(forgotten(&nowhere, "ada"));
}

/// What is owed somebody who left and cannot be struck off is tried once, sent to nobody, and
/// ends the delivery.
#[cfg(unix)]
#[tokio::test]
async fn what_is_owed_somebody_who_left_ends_a_delivery_that_cannot_strike_it_off() {
    use std::os::unix::fs::PermissionsExt as _;
    if lemonfiber_platform::host::running_as().is_some_and(|(user, _)| user == 0) {
        return;
    }
    let http = Fake::always(Answer::reply(200, "{}"));
    let ctx = machine("notify-closed", Arc::clone(&http));
    let ctx = held_by(&ctx, Recognising::knowing_nobody());
    let path = keeping(&ctx, &chosen(&["ada"]));
    ready(&ctx, "ada");
    let within = path.parent().unwrap_or(&path);
    let to = |mode: u32| std::fs::set_permissions(within, std::fs::Permissions::from_mode(mode));
    assert!(to(0o500).is_ok());

    delivered(&ctx, &path, "house").await;

    assert!(to(0o700).is_ok());
    assert!(http.requests().is_empty());
    assert_eq!(house(&ctx).owed.len(), 1);
}
