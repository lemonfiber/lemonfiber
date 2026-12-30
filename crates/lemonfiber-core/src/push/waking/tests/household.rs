//! A member's own phone is woken only while their account stands and is on.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::household::Recognising;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::delivered;
use super::{reaching, readable};
use crate::app::Ctx;
use crate::model::DeliveryOutcome;
use crate::notify::standing::UNASKED;
use crate::ports::service::Household;
use crate::push::telling::forgotten;
use crate::push::{Kept, Record};

/// A phone called `name` that `owner` registered, owed one message.
fn phone(name: &str, owner: Option<&str>) -> Record {
    Record {
        name: name.to_owned(),
        owner: owner.map(str::to_owned),
        ..readable()
    }
}

/// `ctx` over `household`, keeping `phones`, and where it keeps them.
fn keeping(ctx: &Ctx, household: Arc<Recognising>, phones: &[Record]) -> (Ctx, PathBuf) {
    let household: Arc<dyn Household> = household;
    let ctx = ctx.clone().with_household(Arc::new(household));
    let path = crate::push::run::kept_at(&ctx).unwrap_or_default();
    let kept = crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
        kept.endpoints = phones.to_vec();
        Ok(())
    });
    assert!(kept.is_ok());
    (ctx, path)
}

/// Every phone kept at `path`.
fn phones(path: &std::path::Path) -> Vec<Record> {
    crate::push::run::read_kept(path)
        .map(|kept| kept.endpoints)
        .unwrap_or_default()
}

#[tokio::test]
async fn the_phone_of_somebody_gone_or_switched_off_is_not_woken_and_stays_registered() {
    let off = Recognising::knowing("ada");
    off.switch_off();
    let left = Recognising::knowing("ada");
    left.withdraw();
    for (name, household, woken) in [
        ("push-stands", Recognising::knowing("ada"), 1),
        ("push-switched-off", off, 0),
        ("push-left-at-the-server", left, 0),
        ("push-old-list", Recognising::knowing("bo"), 0),
    ] {
        let http = Fake::distributing(vec![("", Answer::reply(201, ""))]);
        let ctx = reaching(&http, name);
        let (ctx, path) = keeping(&ctx, household, &[phone("pixel", Some("ada"))]);

        delivered(&ctx, &path, "pixel").await;

        assert_eq!(http.octets().len(), woken, "{name}");
        let owing: Vec<usize> = phones(&path).iter().map(|one| one.owing.len()).collect();
        assert_eq!(owing, [0], "{name}");
    }
}

#[tokio::test]
async fn a_members_phone_waits_and_says_so_while_the_household_cannot_be_asked() {
    let http = Fake::distributing(vec![("", Answer::reply(201, ""))]);
    let ctx = reaching(&http, "push-household-dark");
    let both = [phone("pixel", Some("ada")), phone("operators", None)];
    let (ctx, path) = keeping(&ctx, Recognising::unreachable(), &both);

    delivered(&ctx, &path, "pixel").await;
    delivered(&ctx, &path, "operators").await;

    assert_eq!(
        http.octets().len(),
        1,
        "the operator's own is asked nothing"
    );
    let kept = phones(&path);
    let pixel = kept.first();
    assert_eq!(pixel.map(|one| one.owing.len()), Some(1));
    assert_eq!(
        pixel.and_then(|one| one.failures.first().map(|last| last.outcome.clone())),
        Some(DeliveryOutcome::Failed(UNASKED.to_owned()))
    );
    assert_eq!(kept.get(1).map(|one| one.owing.len()), Some(0));
}

#[tokio::test]
async fn the_phones_of_somebody_removed_are_taken_away_and_nobody_elses() {
    let http = Fake::always(Answer::reply(201, ""));
    let ctx = reaching(&http, "push-forgotten");
    let every = [
        phone("adas", Some("ada")),
        phone("bos", Some("bo")),
        phone("operators", None),
    ];
    let (ctx, path) = keeping(&ctx, Recognising::knowing_nobody(), &every);

    assert!(forgotten(&ctx, "ada"));
    assert!(forgotten(&ctx, "ada"));

    let left: Vec<String> = phones(&path).into_iter().map(|one| one.name).collect();
    assert_eq!(left, ["bos", "operators"]);
    let nowhere = crate::test_support::a_context().build();
    assert!(forgotten(&nowhere, "ada"));
}
