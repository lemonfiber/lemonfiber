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
