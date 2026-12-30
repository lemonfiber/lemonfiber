use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::proving::Proving;
use serde_json::json;

use super::super::tests::{about, agreed, at, machine, serving, told, who, HERE, ID, LAN};
use crate::app::targets::connected::recorded;
use crate::app::{Connecting, Ctx, Owning};
use crate::error::codes::connect as codes;
use crate::model::ConnectionStanding;

const MOVED: &str = "http://192.168.1.20:8097";

fn moving(agreement: Option<&str>) -> Owning {
    Owning::Move(Connecting {
        address: MOVED.to_owned(),
        household: None,
        certificate: None,
        agreement: agreement.map(str::to_owned),
        agree_start_over: false,
    })
}

/// The address the record of the connection holds, for the household and for the line.
fn address(ctx: &Ctx) -> Option<(String, String)> {
    recorded(ctx)
        .ok()
        .flatten()
        .map(|one| (one.address, one.line.address))
}

fn both(address: &str) -> (String, String) {
    (address.to_owned(), address.to_owned())
}

/// The machine `name` with the server connected at [`LAN`], and its transport.
async fn connected(name: &str) -> (Ctx, Arc<Fake>) {
    let http = serving(who(ID, true), &[]);
    let ctx = machine(name, &http, &crate::test_support::egress::ran());
    assert!(Box::pin(agreed(&ctx)).await.is_ok());
    (ctx, http)
}

#[tokio::test(start_paused = true)]
async fn the_same_server_at_another_address_is_offered_and_reached_there_after_the_yes() {
    let (ctx, _) = connected("moving").await;

    let offered = told(&ctx, &moving(None)).await;
    assert_eq!(
        offered.as_ref().map(|one| one.standing),
        Ok(ConnectionStanding::Moving)
    );
    assert_eq!(address(&ctx), Some(both(LAN)));
    assert_eq!(
        told(&ctx, &moving(Some("another"))).await.err(),
        Some(codes::CONNECTION_OFFER_MOVED)
    );
    let name = offered
        .ok()
        .and_then(|one| one.agreement)
        .unwrap_or_default();
    assert_eq!(
        told(&ctx.clone().rehearsing(), &moving(Some(&name)))
            .await
            .map(|one| one.standing),
        Ok(ConnectionStanding::Moving)
    );
    assert_eq!(address(&ctx), Some(both(LAN)));

    assert_eq!(
        told(&ctx, &moving(Some(&name)))
            .await
            .map(|one| one.standing),
        Ok(ConnectionStanding::Waiting)
    );
    assert_eq!(address(&ctx), Some(both(MOVED)));
}

#[tokio::test(start_paused = true)]
async fn another_server_at_the_new_address_is_refused_and_nothing_is_changed() {
    let (mut ctx, _) = connected("moving-another").await;
    let another = about().replace(ID, "another");
    ctx.seams.program = Proving::exiting(
        0,
        &json!({
            "address": HERE, "certificate_sha256": null, "trusted": true,
            "status": 200, "location": null, "body": another,
        })
        .to_string(),
    );
    ctx = ctx.with_http(Fake::by_path(vec![("/about", Answer::reply(200, another))]));

    assert_eq!(
        told(&ctx, &moving(None)).await.err(),
        Some(codes::NOT_ONE_SERVER)
    );
    assert_eq!(address(&ctx), Some(both(LAN)));
}

/// Its id is the right one there, since lemonfiber passes on what the server answers.
#[tokio::test(start_paused = true)]
async fn an_address_where_a_service_of_the_stack_answers_is_refused_and_nothing_is_changed() {
    let (mut ctx, _) = connected("moving-here").await;
    let engine = |port: u16| {
        let running = crate::test_support::media::running();
        Arc::new(running.publishing(&[(crate::test_support::media::ADAPTER, "0.0.0.0", port)]))
    };

    ctx.seams.engine = engine(8097);
    assert_eq!(told(&ctx, &moving(None)).await.err(), Some(codes::OUR_OWN));
    assert_eq!(address(&ctx), Some(both(LAN)));

    ctx.seams.engine = engine(8098);
    assert!(told(&ctx, &moving(None)).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn an_address_the_stack_cannot_reach_it_at_is_put_back() {
    let (ctx, _) = connected("moving-back").await;
    let name = told(&ctx, &moving(None))
        .await
        .ok()
        .and_then(|one| one.agreement)
        .unwrap_or_default();
    let ctx = ctx.with_http(Fake::by_path(vec![
        ("/about", Answer::reply(200, about())),
        (at("who"), Answer::unreached("refused")),
    ]));

    assert_eq!(
        told(&ctx, &moving(Some(&name))).await.err(),
        Some(codes::FILLER_SILENT)
    );
    assert_eq!(address(&ctx), Some(both(LAN)));
}

#[tokio::test(start_paused = true)]
async fn nothing_is_moved_where_nothing_is_connected() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("moving-none", &http, &crate::test_support::egress::ran());
    assert_eq!(
        told(&ctx, &moving(None)).await.err(),
        Some(codes::NOT_CONNECTED)
    );
}

/// Naming a new address alone leaves the household's as it was, and naming it for both
/// leaves none of its own.
#[tokio::test(start_paused = true)]
async fn the_households_address_stays_unless_another_is_given() {
    let (ctx, _) = connected("moving-household").await;
    let household = "http://192.168.1.20:9000";
    let changed = crate::app::record::changed::<Option<crate::app::targets::connected::Connected>>(
        &ctx,
        crate::config::paths::CONNECTED,
        &mut |kept| {
            if let Some(kept) = kept {
                kept.household = Some(household.to_owned());
            }
        },
    );
    assert!(changed.is_ok());

    for (given, stays) in [(None, Some(household)), (Some(MOVED), None)] {
        let asked = Owning::Move(Connecting {
            address: MOVED.to_owned(),
            household: given.map(str::to_owned),
            certificate: None,
            agreement: None,
            agree_start_over: false,
        });
        let offered = told(&ctx, &asked).await;
        assert_eq!(
            offered.map(|one| one.server.and_then(|server| server.household)),
            Ok(stays.map(str::to_owned))
        );
    }
}
