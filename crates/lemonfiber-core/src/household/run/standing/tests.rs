use std::collections::BTreeMap;

use lemonfiber_fixtures::scratch::Scratch;

use super::{close_taken_up, Seen, RECORD};
use crate::app::Ctx;
use crate::config::Settings;
use crate::invitation::{Offer, Offers};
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

/// An offer another act records between the reading of the household and the closing stays,
/// as does one the decline service took back at its lapse.
#[test]
fn an_offer_recorded_between_the_reading_and_the_closing_stays() {
    let scratch = Scratch::named("closing-meanwhile");
    let ctx = keeping_in(&scratch);
    let before = offered_to(&ctx, &["1", "2", "3", "6"]);
    crate::app::record::keep_beside(&ctx, RECORD, &offered_to(&ctx, &["1", "2", "3", "5", "6"]));
    let household = [account("1", true), account("2", false)];
    let removed = BTreeMap::from([("6".to_owned(), "somebody-6".to_owned())]);

    close_taken_up(
        &ctx,
        &Seen {
            household: &household,
            offers: &before,
        },
        &removed,
    );

    assert_eq!(on_record(&ctx), ["2", "5", "6"]);
}
