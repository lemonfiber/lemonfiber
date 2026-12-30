use std::sync::Arc;

use super::{lacking, Lacking};
use crate::app::Ctx;
use crate::pass::{File, Key, KEY_BYTES, SERVICE};
use crate::ports::docker::{Health, Lifecycle};
use crate::screening::door::Unrouted;
use crate::test_support::{a_context, Reporting};

/// A household whose every bundled part is recorded, under `domain`, with the pass
/// service's key where it is `keyed`, over `engine`.
fn household(tag: &str, domain: Option<&str>, keyed: bool, engine: Reporting) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("lacking-{tag}"));
    let at = scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&at);
    let project = at.join("stack");
    let mut ctx = a_context()
        .holding(scratch)
        .engine(Arc::new(engine))
        .build();
    ctx.settings.env_file = Some(at.join(".env"));
    ctx.settings.stack_dir = Some(project);
    ctx.settings.household_domain = domain.map(str::to_owned);
    let kept = crate::app::project::directory(&ctx)
        .unwrap_or_default()
        .join("config")
        .join(SERVICE);
    assert!(std::fs::create_dir_all(&kept).is_ok());
    crate::test_support::adapted::parts_recorded(&ctx);
    if keyed {
        let key = Key::of([7; KEY_BYTES]).written();
        assert!(std::fs::write(kept.join(File::Key.name()), key).is_ok());
        assert!(crate::app::project::passing::key(&ctx).is_some(), "{tag}");
    }
    ctx
}

/// An engine holding the pass service in `lifecycle`.
fn passing(lifecycle: Lifecycle) -> Reporting {
    Reporting::holding(&[SERVICE], lifecycle, Health::Healthy)
}

#[tokio::test]
async fn a_browser_plays_where_it_has_an_address_and_the_pass_service_runs() {
    let ctx = household(
        "nothing",
        Some("home.lan"),
        true,
        passing(Lifecycle::Running),
    );
    assert_eq!(lacking(&ctx).await, None);
}

#[tokio::test]
async fn the_first_part_missing_is_what_is_lacking() {
    let running = || passing(Lifecycle::Running);
    for (tag, domain, keyed, engine, said) in [
        (
            "domain",
            None,
            true,
            running(),
            Lacking::Route(Unrouted::Domain),
        ),
        (
            "reserved",
            Some("house.test"),
            true,
            running(),
            Lacking::Route(Unrouted::Domain),
        ),
        ("key", Some("home.lan"), false, running(), Lacking::Pass),
        (
            "stopped",
            Some("home.lan"),
            true,
            passing(Lifecycle::Exited),
            Lacking::Pass,
        ),
        (
            "missing",
            Some("home.lan"),
            true,
            Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy),
            Lacking::Pass,
        ),
        (
            "engine",
            Some("home.lan"),
            true,
            Reporting::absent(),
            Lacking::Answer,
        ),
    ] {
        let ctx = household(tag, domain, keyed, engine);
        assert_eq!(lacking(&ctx).await.as_ref(), Some(&said), "{tag}");
        assert!(!said.said().is_empty());
    }
}

#[test]
fn every_way_out_names_the_command_that_takes_it() {
    for (lacks, command) in [
        (
            Lacking::Route(Unrouted::Unread),
            "lemonfiber plugin installed",
        ),
        (
            Lacking::Route(Unrouted::Proxy),
            "lemonfiber plugin install caddy",
        ),
        (
            Lacking::Route(Unrouted::Guard),
            "lemonfiber plugin install door",
        ),
        (
            Lacking::Route(Unrouted::Contested("one and two each guard".to_owned())),
            "lemonfiber wiring fill",
        ),
        (
            Lacking::Route(Unrouted::Domain),
            "lemonfiber settings set domain=<domain>",
        ),
        (Lacking::Pass, "lemonfiber up"),
        (Lacking::Answer, "lemonfiber doctor"),
    ] {
        let remedy = lacks.remedy();
        assert!(!remedy.action.is_empty(), "{lacks:?}");
        assert_eq!(remedy.detail.as_deref(), Some(command), "{lacks:?}");
    }
}

/// The state is said wherever the operator looks for as long as it lasts, and is gone once
/// one of the two is chosen.
#[tokio::test]
async fn two_guards_and_none_chosen_are_named_by_the_status_until_one_is_chosen() {
    let ctx = household(
        "two-guards",
        Some("home.lan"),
        true,
        passing(Lifecycle::Running),
    );
    let mut register = crate::app::plugins::read(&ctx).unwrap_or_default();
    assert!(register
        .record(crate::test_support::a_stream_guard(1))
        .is_ok());
    let kept = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(
        kept.with_file_name(crate::config::paths::PLUGINS),
        register.to_json().unwrap_or_default()
    )
    .is_ok());

    let undecided = crate::app::engine::status(&ctx, &[])
        .await
        .ok()
        .and_then(|report| report.undecided);
    assert!(
        undecided.as_ref().is_some_and(|said| {
            said.contains("door and stream-guard") && said.contains("`lemonfiber wiring fill`")
        }),
        "{undecided:?}"
    );
    assert_eq!(
        lacking(&ctx).await,
        undecided.map(|said| Lacking::Route(Unrouted::Contested(said)))
    );

    assert!(
        crate::config::store::set(&kept, crate::wiring::FILLS_KEY, "stream.guard=door").is_ok()
    );
    let settled = crate::app::engine::status(&ctx, &[]).await;
    assert!(
        settled
            .as_ref()
            .is_ok_and(|report| report.undecided.is_none()),
        "{settled:?}"
    );
}
