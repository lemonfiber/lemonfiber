//! What an act that let a plugin's services reach the core connects them to it with.

use super::*;
use crate::seed::run::told_the_core;
use crate::test_support::adapted::answered;
use crate::test_support::letting::recorded;
use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_ports::service::Handed;

/// Where the renderer is provisioned.
const PROVISION: &str = "/lemonfiber/metrics.render/v1/provision";

/// The service filling `metrics.render`, and the plugin that brings it.
const RENDERER: &str = "grafana";
const PLUGIN: &str = "rendering";

/// A machine whose one plugin brings the renderer, which reaches the core at an address the
/// operator wrote.
fn machine(tag: &str) -> Ctx {
    let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("told-the-core-{tag}"));
    let http = Fake::by_path(vec![(PROVISION, answered(&Handed::Changed))]);
    let mut ctx = contracted_ctx(&project, RENDERER, true, http);
    ctx.settings.stack_dir = Some(project.join("data").join("stack"));
    ctx.settings.companion = Some(project.to_path_buf());
    ctx.settings.events_address = Some("https://lemonfiber.example:8471".to_owned());
    recorded(&ctx, contracted(PLUGIN, RENDERER, render::CAPABILITY));
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let key = crate::plugin::key_file(&directory, RENDERER);
    assert!(std::fs::create_dir_all(key.parent().unwrap_or(&key)).is_ok());
    assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
    ctx.holding(project)
}

#[tokio::test]
async fn a_plugins_renderer_is_connected_and_another_plugins_is_left_alone() {
    let ctx = machine("own");

    let own = told_the_core(&ctx, PLUGIN).await;
    let other = told_the_core(&ctx, "elsewhere").await;

    assert!(
        matches!(own.as_slice(), [one] if one.state == State::Wired),
        "{own:?}"
    );
    assert!(other.is_empty(), "{other:?}");
}

/// **What is installed that cannot be read is a connection that failed**, never one that was
/// not owed.
#[tokio::test]
async fn a_record_that_cannot_be_read_is_a_connection_that_failed() {
    let ctx = machine("unread");
    if let Some(kept) = crate::app::plugins::kept_at(&ctx) {
        assert!(std::fs::write(kept, "{").is_ok());
    }

    let told = told_the_core(&ctx, PLUGIN).await;

    assert!(
        matches!(told.as_slice(), [one] if matches!(one.state, State::Failed { .. })),
        "{told:?}"
    );
}

/// `ctx` with a stack only one act holds at a time, and what is there to connect.
fn held_by_one(ctx: Ctx) -> (Ctx, crate::wiring::Fillers) {
    let files = lemonfiber_fixtures::remembering::Remembering::default();
    let ctx = ctx.with_filesystem(std::sync::Arc::new(files));
    let Some((_, _, fillers)) = crate::seed::run::managed(&ctx) else {
        unreachable!("the stack and the record read");
    };
    (ctx, fillers)
}

/// A seed reads what may reach the core once no other act holds the stack, so an approval that
/// ends meanwhile gets no key.
#[tokio::test(start_paused = true)]
async fn what_may_reach_the_core_is_read_once_the_stack_is_held() {
    let (ctx, fillers) = held_by_one(machine("raced"));
    let claim = crate::app::engine::claimed(&ctx, "credentials revoke").await;

    let (seeded, ()) = tokio::join!(super::super::fenced::seeded(&ctx, &fillers), async {
        let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
        assert!(std::fs::write(kept, "{").is_ok());
        if let Ok(claim) = claim {
            crate::app::engine::released(claim).await;
        }
    });

    assert!(seeded.is_err(), "{seeded:?}");
}

/// A stack another act keeps holding leaves the connections to the core failed and named, and
/// the renderer as it was.
#[tokio::test(start_paused = true)]
async fn a_stack_that_stays_held_leaves_the_core_unconnected_and_says_so() {
    let (ctx, fillers) = held_by_one(machine("held"));
    let claim = crate::app::engine::claimed(&ctx, "up").await;

    let seeded = super::super::fenced::seeded(&ctx, &fillers).await;
    let again = crate::seed::run::rerender(&ctx).await;

    assert!(
        seeded
            .as_ref()
            .is_ok_and(|told| matches!(told.as_slice(), [one]
            if matches!(one.state, State::Failed { .. }))),
        "{seeded:?}"
    );
    assert!(matches!(again, Some(State::Failed { .. })), "{again:?}");
    drop(claim);
}

/// The renderer is handed dashboards that changed only while nothing else holds the stack, so
/// none is given a key an act is ending.
#[tokio::test(start_paused = true)]
async fn dashboards_that_changed_reach_the_renderer_only_with_the_stack_held() {
    let (ctx, _) = held_by_one(machine("followed"));
    let http = Fake::by_path(vec![(PROVISION, answered(&Handed::Changed))]);
    let ctx = ctx.with_http(http.clone());
    let handed = || {
        let sent = http.requests();
        sent.iter()
            .filter(|one| one.url.ends_with(PROVISION))
            .count()
    };
    let claim = crate::app::engine::claimed(&ctx, "credentials revoke").await;

    crate::seed::run::follow(&ctx).await;
    assert_eq!(handed(), 0);

    if let Ok(claim) = claim {
        crate::app::engine::released(claim).await;
    }
    crate::seed::run::follow(&ctx).await;
    assert_eq!(handed(), 1);
}
