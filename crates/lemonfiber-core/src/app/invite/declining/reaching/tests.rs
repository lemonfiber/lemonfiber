use std::sync::Arc;

use super::{networks, shared};
use crate::app::Ctx;
use crate::ports::docker::{Engine as _, Health, Lifecycle};
use lemonfiber_fixtures::support::Reporting;

/// The service `name` running on `networks`.
fn running(name: &str, networks: &[&str]) -> Reporting {
    Reporting::holding(&[name], Lifecycle::Running, Health::Healthy).labelled(name, None, networks)
}

/// A machine whose engine says `engine`.
fn machine(engine: Reporting) -> Ctx {
    let mut ctx = crate::test_support::a_context().build();
    ctx.seams.engine = Arc::new(engine);
    ctx
}

/// The two reach each other only on a network the engine says both are on. Where it does not
/// say on which either is, it is not known.
#[tokio::test]
async fn two_services_reach_each_other_on_a_network_both_are_on() {
    for (page, server, told) in [
        (&["one", "both"][..], &["both"][..], Some(true)),
        (&["one"][..], &["other"][..], Some(false)),
        (&[][..], &["other"][..], None),
        (&["one"][..], &[][..], None),
    ] {
        let ctx = machine(running("page", page).alongside(running("server", server)));

        assert_eq!(
            shared(&ctx, "page", "server").await,
            told,
            "{page:?} {server:?}"
        );
    }
    let alone = machine(running("page", &["one"]));
    assert_eq!(shared(&alone, "page", "server").await, None);
    let silent = machine(Reporting::absent());
    assert_eq!(shared(&silent, "page", "server").await, None);
}

/// A service behind a fence is on the networks of the fence it runs inside.
#[tokio::test]
async fn a_service_inside_another_is_on_the_networks_of_that_one() {
    let fence = running("page-fence", &["both"]);
    let project = crate::test_support::a_context().build().settings.project;
    let listed = fence.list(&project).await.unwrap_or_default();
    let host = listed.first().map(|one| one.id.clone()).unwrap_or_default();
    let engine = running("page", &[])
        .within("page", &host)
        .alongside(fence)
        .alongside(running("server", &["both"]));
    let containers = engine.list(&project).await.unwrap_or_default();

    let both = ["both".to_owned()];
    assert_eq!(networks(&containers, "page"), Some(&both[..]));
    assert_eq!(shared(&machine(engine), "page", "server").await, Some(true));
}
