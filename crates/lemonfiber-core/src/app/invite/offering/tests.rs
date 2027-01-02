use lemonfiber_fixtures::scratch::Scratch;

use super::{Held, RECORD, begun, making, unrecorded};
use crate::app::Ctx;
use crate::config::Settings;
use crate::invitation::{Offer, Offers, Spent, Stage};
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
        claim: None,
        sealed: None,
        code: false,
        stage: Stage::Ready,
        made: true,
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
        .keys()
        .cloned()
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
        offers: offered_to(&ctx, before),
    };

    assert!(begun(&ctx, &held, (&account("4", false), true), unrecorded).is_ok());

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

/// An account being made is on record from before it exists until its offer is, and the offer
/// is unfinished: nothing opens it yet.
#[test]
fn an_account_being_made_is_on_record_before_it_exists() {
    let scratch = Scratch::named("offering-making");
    let ctx = keeping_in(&scratch);
    let read = || crate::invitation::on_record(&ctx).unwrap_or_default();
    let held = Held {
        household: None,
        spent: Spent::default(),
        offers: Offers::default(),
    };

    assert!(making(&ctx, "Somebody-4", true).is_ok());
    assert!(read().making.contains_key("somebody-4"));
    assert!(begun(&ctx, &held, (&account("4", false), true), unrecorded).is_ok());

    let offers = read();
    assert!(offers.making.is_empty());
    assert!(
        offers
            .get("4")
            .is_some_and(|one| one.stage == Stage::Unfinished
                && one.claim.is_none()
                && one.sealed.is_none())
    );

    assert!(making(&ctx, "ed", true).is_ok() && making(&ctx, "Ed", false).is_ok());
    assert!(read().making.is_empty());
}

/// Who made an account is what an offer still on record of it says, whatever another offer on it
/// says since, and one of which nothing is on record was there.
#[test]
fn who_made_an_account_stays_as_it_was_said() {
    for (tag, before, made) in [("ours", &["4"][..], true), ("theirs", &[], false)] {
        let scratch = Scratch::named(&format!("offering-again-{tag}"));
        let ctx = keeping_in(&scratch);
        crate::app::record::keep_beside(&ctx, RECORD, &offered_to(&ctx, before));
        let held = Held {
            household: None,
            spent: Spent::default(),
            offers: offered_to(&ctx, before),
        };

        assert!(begun(&ctx, &held, (&account("4", false), false), unrecorded).is_ok());

        let offers = crate::invitation::on_record(&ctx).unwrap_or_default();
        assert_eq!(offers.get("4").map(|one| one.made), Some(made), "{tag}");
        assert_eq!(offers.keeps(Some(&account("4", false))), !made, "{tag}");
    }
}
