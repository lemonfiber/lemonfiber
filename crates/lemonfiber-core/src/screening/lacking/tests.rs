use std::sync::Arc;

use super::{installing, lacking, Lacking};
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
        assert_eq!(lacking(&ctx).await, Some(said), "{tag}");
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

#[test]
fn a_part_this_build_does_not_carry_is_named_without_a_command() {
    let remedy = installing("Install it", "nothing.fills");
    assert_eq!(remedy.action, "Install it");
    assert_eq!(remedy.detail, None);
}
