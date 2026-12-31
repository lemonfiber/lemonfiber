//! What a start says of its cost before the yes to its installs, against what the start then
//! does.

use lemonfiber_fixtures::networked::Networked;

use super::*;
use crate::model::CreatedAgain;
use crate::ports::docker::{Endpoint, Network, Networks as _};
use crate::stack::compose::Action;

/// The report of `came`, which was carried out.
fn reported(came: Result<LifecycleReport, Box<crate::error::Problem>>) -> LifecycleReport {
    came.unwrap_or_else(|why| unreachable!("it answers with its report: {why:?}"))
}

/// A service of the form that is neither the part offered nor its adapter.
async fn beside(ctx: &Ctx) -> String {
    reported(up(&ctx.clone().rehearsing(), None).await)
        .plan
        .services
        .into_iter()
        .find(|service| service != PART && service != ADAPTER)
        .unwrap_or_else(|| unreachable!("the form holds more than the part"))
}

/// A machine as [`fresh`] makes it over `networks`, which also holds a stopped container of
/// the service it answers with.
async fn stopped(name: &str, serving: &Arc<Serving>, networks: &Arc<Networked>) -> (Ctx, String) {
    let mut ctx = fresh(name, serving);
    ctx.seams.networks = networks.clone();
    let service = beside(&ctx).await;
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[ADAPTER], Lifecycle::Running, Health::Healthy)
            .publishing(&[(ADAPTER, "127.0.0.1", 8080)])
            .alongside(Reporting::holding(
                &[service.as_str()],
                Lifecycle::Exited,
                Health::None,
            )),
    );
    (ctx, service)
}

/// What a start of `ctx` names as created again before the yes, rehearsed, before the yes to
/// a switch, and once it was started with that yes.
async fn told(ctx: &Ctx) -> [Vec<CreatedAgain>; 4] {
    let before = reported(up(ctx, None).await);
    assert!(before.offer.is_some() && before.command.is_empty());
    let rehearsed = reported(up(&ctx.clone().rehearsing(), None).await);
    let switching = reported(switch(ctx, None).await);
    let said = before.created_again.clone();
    let agreed = yes(before);

    let opened = crate::app::start_progress(ctx, &library(), &[], agreed.as_ref()).await;
    let (_, held) = opened.unwrap_or_else(|why| unreachable!("the start runs: {why:?}"));
    let after = crate::app::started(ctx, &library(), &[], (Some(1), &held)).await;

    [
        said,
        rehearsed.created_again,
        switching.created_again,
        reported(after).created_again,
    ]
}

/// The endpoint a container has on `network`.
fn on(network: &Network) -> Endpoint {
    Endpoint {
        network: network.name.clone(),
        id: network.id.clone(),
        address: None,
        aliases: Vec::new(),
    }
}

/// A stopped service whose network is gone is named before the yes as the start names it.
#[tokio::test]
async fn one_that_lost_its_network_is_named_before_the_yes_as_after_it() {
    let networks = Networked::none();
    let (ctx, service) = stopped("costing-gone", &watching(), &networks).await;
    networks.starting_on(&format!("id-{service}"), "lemonfiber_went");

    let named = vec![CreatedAgain {
        service,
        running: false,
    }];

    assert_eq!(told(&ctx).await, [(); 4].map(|()| named.clone()));
}

/// A stopped service on a network the start makes anew is named before the yes as the start
/// names it, while that network is still there.
#[tokio::test]
async fn one_whose_network_is_made_anew_is_named_before_the_yes_as_after_it() {
    let first = fresh("costing-anew-first", &watching());
    let declared = reported(up(&first.rehearsing(), None).await).networks_created;
    let Some(name) = declared.first() else {
        unreachable!("a start of the form makes a network")
    };
    let mut old = Network {
        name: name.clone(),
        declared: name.trim_start_matches("lemonfiber_").to_owned(),
        id: "an-earlier-one".to_owned(),
        ..Network::default()
    };
    old.shape.ip_range = Some("10.9.9.0/28".to_owned());
    let networks = Networked::with(vec![old.clone()]);
    let (ctx, service) = stopped("costing-anew", &watching(), &networks).await;
    networks.standing(&format!("id-{service}"), on(&old));

    let named = vec![CreatedAgain {
        service,
        running: false,
    }];

    assert_eq!(told(&ctx).await, [(); 4].map(|()| named.clone()));
}

/// A stopped service on a network only the part to be installed declares is not named: the
/// start keeps that network.
#[tokio::test]
async fn one_on_a_network_the_install_declares_is_named_neither_before_nor_after() {
    let networks = Networked::none();
    let mut first = fresh("costing-kept-first", &watching());
    first.seams.networks = networks.clone();
    let agreed = yes(reported(up(&first, None).await));
    let opened = crate::app::start_progress(&first, &library(), &[], agreed.as_ref()).await;
    assert!(opened.is_ok(), "{:?}", opened.err());
    let held = networks.networks("lemonfiber").await.unwrap_or_default();
    let Some(own) = held.iter().find(|one| one.name.contains(ADAPTER)).cloned() else {
        unreachable!("the adapter has a network: {held:?}")
    };

    let networks = Networked::with(held);
    let (ctx, service) = stopped("costing-kept", &watching(), &networks).await;
    networks.standing(&format!("id-{service}"), on(&own));

    assert_eq!(told(&ctx).await, [(); 4].map(|()| Vec::new()));
}

/// What a start of fewer forms leaves out is said before the yes as it is after the start, and
/// a switch, which stops what it leaves, says nothing of it.
#[tokio::test]
async fn a_start_of_fewer_forms_says_what_it_leaves_out_before_the_yes_as_after_it() {
    let ctx = fresh("costing-fewer", &watching());
    let mut returning = crate::autostart::run::load(&ctx);
    returning.started(&["tv".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);

    let before = reported(up(&ctx, None).await);
    let rehearsed = reported(up(&ctx.clone().rehearsing(), None).await);
    let switching = reported(switch(&ctx, None).await);
    let said = before.narrowed.clone().unwrap_or_default();
    let agreed = yes(before);
    let opened = crate::app::start_progress(&ctx, &library(), &[], agreed.as_ref()).await;
    assert!(opened.is_ok(), "{:?}", opened.err());
    let carried_out = LifecycleReport {
        rehearsed: false,
        status: Some(0),
        ..rehearsed.clone()
    };
    let after = crate::autostart::run::narrowed(&ctx, &Action::Up, &library(), &carried_out);

    assert!(
        said.contains("would then only look after library"),
        "{said}"
    );
    assert_eq!(rehearsed.narrowed.as_deref(), Some(said.as_str()));
    assert_eq!(switching.narrowed, None);
    let done = said
        .replace("would then only look", "now only looks")
        .replace("would no longer run", "no longer runs");
    assert_eq!(after, Some(done));
}
