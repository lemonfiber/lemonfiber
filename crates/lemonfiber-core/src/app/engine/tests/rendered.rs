//! A start asks the engine's host for its render devices and hands them, with the group owning
//! them, to the service that takes them, and hands none where the host holds none.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::{spoke, Recording};
use lemonfiber_manifest::container::RENDER_DEVICE;

use super::sweeping::{machine_running, running};
use crate::stack::compose::Action;

/// The media server's lines of the project a start writes on a host answering `group` as the
/// one owning its render devices.
async fn started(name: &str, group: &str) -> Vec<String> {
    let networks = Networked::holding(&[("lemonfiber", "theirs")]);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (_dir, ctx) = machine_running(name, &networks, runner, running(&[]));
    let ctx = ctx.with_program(crate::test_support::fencing::ready(Proving::exited(
        0, group,
    )));
    crate::test_support::adapted::parts_recorded(&ctx);

    let came_to = Box::pin(crate::app::engine::lifecycle(
        &ctx,
        &["library".to_owned()],
        &Action::Up,
    ))
    .await;

    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let written = std::fs::read_to_string(directory.join(crate::project::FILE)).unwrap_or_default();
    let entry: Vec<String> = written
        .lines()
        .skip_while(|line| *line != "  jellyfin:")
        .enumerate()
        .take_while(|(at, line)| *at == 0 || line.starts_with("   "))
        .map(|(_, line)| line.trim().to_owned())
        .collect();
    assert!(!entry.is_empty(), "{came_to:?}: {written}");
    entry
}

#[tokio::test]
async fn a_start_hands_the_media_server_the_render_devices_of_a_host_that_has_them() {
    let device = format!("{RENDER_DEVICE}:{RENDER_DEVICE}");
    let handed = |entry: &[String], value: &str| entry.iter().any(|line| line.contains(value));

    let with = started("rendered", "44\n").await;
    assert!(handed(&with, &device), "{with:?}");
    assert!(
        handed(&with, "group_add") && handed(&with, "44"),
        "{with:?}"
    );

    let without = started("unrendered", "").await;
    assert!(!handed(&without, RENDER_DEVICE), "{without:?}");
    assert!(!handed(&without, "group_add"), "{without:?}");
}
