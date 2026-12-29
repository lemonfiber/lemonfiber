use std::collections::BTreeSet;

use lemonfiber_fixtures::scratch::Scratch;

use super::{recorded_now, Held, RECORD};
use crate::app::Ctx;
use crate::config::Settings;
use crate::invitation::{Offer, Offers, Spent};
use crate::ports::service::Member;
use crate::test_support::a_context;

/// A context keeping its records in `scratch`.
fn keeping_in(scratch: &Scratch) -> Ctx {
    let _ = std::fs::create_dir_all(scratch);
    a_context()
        .settings(Settings {
            env_file: Some(scratch.join(".env")),
            ..Settings::default()
        })
        .build()
}

/// An offer made an hour ago.
fn an_hour_ago(ctx: &Ctx) -> Offer {
    Offer {
        offered: ctx.hours_ago(1),
        lapses: ctx.hours_ago(-47),
        decline: None,
        claim: None,
        unfinished: false,
    }
}

/// The record holding `each`, every one of them offered an hour ago.
fn offered_to(ctx: &Ctx, each: &[&str]) -> Offers {
    each.iter()
        .map(|id| ((*id).to_owned(), an_hour_ago(ctx)))
        .collect()
}

/// The accounts on record now.
fn on_record(ctx: &Ctx) -> Vec<String> {
    crate::app::record::beside::<Offers>(ctx, RECORD)
        .into_keys()
        .collect()
}

/// An account under `id`, claimed where `claimed`.
fn account(id: &str, claimed: bool) -> Member {
    Member {
        id: id.to_owned(),
        name: format!("somebody-{id}"),
        claimed,
        tells_password: true,
        last_signed_in: None,
        ..Member::default()
    }
}

/// Offer account `4`, with `before` on record when `household` was read and `now` on record
/// since, and say who is on record after.
fn offering(
    tag: &str,
    household: Option<Vec<Member>>,
    before: &[&str],
    now: &[&str],
) -> Vec<String> {
    let scratch = Scratch::named(&format!("offering-{tag}"));
    let ctx = keeping_in(&scratch);
    crate::app::record::keep_beside(&ctx, RECORD, &offered_to(&ctx, now));
    let held = Held {
        household,
        spent: Spent::default(),
        standing: BTreeSet::new(),
        offers: offered_to(&ctx, before),
    };

    assert!(recorded_now(&ctx, &held, &account("4", false)));

    on_record(&ctx)
}

/// A household that was not read closes no offer.
#[test]
fn an_unread_household_closes_no_offer() {
    assert_eq!(
        offering("unread", None, &["1", "2"], &["1", "2"]),
        ["1", "2", "4"]
    );
}

/// A household that was read closes what it shows taken up or gone, and leaves an offer
/// another act recorded after it was read.
#[test]
fn an_offer_recorded_by_another_act_meanwhile_is_kept() {
    let household = vec![account("1", true), account("2", false)];

    assert_eq!(
        offering(
            "meanwhile",
            Some(household),
            &["1", "2", "3"],
            &["1", "2", "3", "5"]
        ),
        ["2", "4", "5"]
    );
}
