//! Holding the metrics renderer to the dashboards the stack generates, and what each answer
//! to its provisioning comes to.

use super::*;
use crate::test_support::adapted::answered;
use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_ports::service::Handed;

/// Where the renderer is provisioned.
const PROVISION: &str = "/lemonfiber/metrics.render/v1/provision";

/// The service filling `metrics.render`.
const RENDERER: &str = "grafana";

/// The address of the web interface the renderer is handed, where one is written.
const SERVED: &str = "https://lemonfiber.example:8471";

/// What holding the renderer comes to where it answers its provisioning with `handed`: keyed
/// where `keyed`, told the web interface's address where it is `served`, and rehearsing
/// where `rehearsing`.
async fn held(
    tag: &str,
    handed: Handed,
    (keyed, served, rehearsing): (bool, Option<&str>, bool),
) -> Option<State> {
    let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("rendering-{tag}"));
    let http = Fake::by_path(vec![(PROVISION, answered(&handed))]);
    let mut ctx = contracted_ctx(&project, RENDERER, keyed, http);
    ctx.dry_run = rehearsing;
    ctx.settings.stack_dir = Some(project.join("data").join("stack"));
    ctx.settings.companion = Some(project.to_path_buf());
    ctx.settings.events_address = served.map(str::to_owned);
    let fillers = fillers_beside(
        Vec::new(),
        &[contracted("rendering", RENDERER, render::CAPABILITY)],
        &project,
    );
    super::super::rendering::seed_renderer(&ctx, &fillers, true)
        .await
        .map(|wiring| wiring.state)
}

#[tokio::test]
async fn a_renderer_provisioned_now_is_wired_and_one_already_holding_it_is_already_wired() {
    let changed = held("changed", Handed::Changed, (true, Some(SERVED), false)).await;
    let unchanged = held("unchanged", Handed::Unchanged, (true, Some(SERVED), false)).await;

    assert_eq!(changed, Some(State::Wired));
    assert_eq!(unchanged, Some(State::AlreadyWired));
}

#[tokio::test]
async fn a_rehearsal_says_what_provisioning_would_change_and_whether_the_renderer_restarts() {
    let changed = held("would", Handed::Changed, (true, Some(SERVED), true)).await;
    let restarting = held(
        "would-restart",
        Handed::OnRestart,
        (true, Some(SERVED), true),
    )
    .await;

    assert_eq!(
        changed,
        Some(State::WouldWire {
            yours: None,
            ours: None
        })
    );
    assert!(
        matches!(&restarting, Some(State::WouldWire { ours: Some(ours), .. })
            if ours.ends_with("may restart to take it up")),
        "{restarting:?}"
    );
}

#[tokio::test]
async fn a_renderer_that_cannot_be_provisioned_or_restarted_says_it_failed() {
    let unrestarted = held(
        "unrestarted",
        Handed::OnRestart,
        (true, Some(SERVED), false),
    )
    .await;
    let unserved = held("unserved", Handed::Changed, (true, None, false)).await;

    assert!(
        matches!(&unrestarted, Some(State::Failed { detail })
            if detail.contains("only once it starts again")),
        "{unrestarted:?}"
    );
    assert!(
        matches!(&unserved, Some(State::Failed { .. })),
        "{unserved:?}"
    );
}

#[tokio::test]
async fn a_renderer_that_cannot_be_asked_is_held_to_nothing() {
    assert_eq!(
        held("unkeyed", Handed::Changed, (false, Some(SERVED), false)).await,
        None
    );
}

#[tokio::test]
async fn a_renderer_that_could_not_start_again_is_provisioned_with_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("rendering-away");
    let http = Fake::by_path(vec![(PROVISION, answered(&Handed::OnRestart))]);
    let mut ctx = contracted_ctx(&project, RENDERER, true, http.clone());
    crate::test_support::drive_gone(&mut ctx);
    let installed = [contracted("rendering", RENDERER, render::CAPABILITY)];
    let fillers = fillers_beside(Vec::new(), &installed, &project);

    let wiring = super::super::rendering::seed_renderer(&ctx, &fillers, true).await;

    assert!(
        wiring
            .as_ref()
            .is_some_and(|one| crate::test_support::left_for_the_drive(&one.state)),
        "{wiring:?}"
    );
    assert!(!http
        .requests()
        .iter()
        .any(|one| one.url.ends_with(PROVISION)));
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_asks_the_renderer_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("rendering-stackless");
    let http = Fake::by_path(Vec::new());
    let mut ctx = contracted_ctx(&project, RENDERER, true, http.clone());
    ctx.stack = crate::test_support::nowhere();

    crate::seed::run::follow(&ctx).await;

    assert!(http.requests().is_empty());
}
