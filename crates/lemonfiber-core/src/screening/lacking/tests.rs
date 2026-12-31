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
            Lacking::Route(Unrouted::Contested(crate::doctor::keeping_out::Contested {
                said: "one and two each guard".to_owned(),
                choosing: "lemonfiber wiring fill stream.guard one".to_owned(),
            })),
            "lemonfiber wiring fill stream.guard one",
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
            said.contains("door and stream-guard") && said.contains("lemonfiber wiring fill")
        }),
        "{undecided:?}"
    );
    let lacks = lacking(&ctx).await;
    assert!(
        matches!(&lacks, Some(Lacking::Route(Unrouted::Contested(one)))
            if undecided.as_ref() == Some(&one.said)
                && one.choosing.starts_with("lemonfiber wiring fill stream.guard ")),
        "{lacks:?}"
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

/// Where the dashboard's panel of the media server leads.
fn panel_of_the_server(
    manifest: &lemonfiber_manifest::Manifest,
    register: &crate::plugin::Register,
    fillers: &crate::wiring::Fillers,
) -> Option<String> {
    use lemonfiber_contract::capabilities::media::serve;
    let (served, _) = fillers.filling(serve::CAPABILITY)?;
    let watched = fillers.fronted_by(served).unwrap_or(served);
    let place = crate::door::Place {
        named: None,
        recorded: Some("192.168.1.20"),
        domain: None,
        environment: crate::platform::Environment::LinuxNative,
    };
    crate::app::showing::panels::panels(
        &manifest.services,
        register.installed(),
        fillers,
        &place,
        "https://search.example/?q=",
        None,
    )
    .groups
    .into_iter()
    .flat_map(|group| group.entries)
    .find(|entry| entry.name == watched.name)
    .map(|entry| entry.link)
}

/// Every answer a reader of the guard's place gives, by the reader: what fills it, what is
/// undecided, where the project puts it and what it fixes for it, where the household asks,
/// what it is offered to them as, where a browser plays and where the dashboard leads.
async fn read_of_the_guard(ctx: &Ctx) -> Vec<(&'static str, String)> {
    use lemonfiber_contract::capabilities::stream::guard;
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack does not read");
    };
    let register = crate::app::plugins::read(ctx).unwrap_or_default();
    let fillers = crate::app::targets::fillers_here(ctx, &manifest);
    let first_party = crate::door::candidates(&manifest.services, register.installed(), &fillers)
        .into_iter()
        .filter(|one| one.facing == Some(crate::door::Facing::Watching))
        .map(|one| (one.id.to_owned(), one.name.to_owned()))
        .collect::<Vec<_>>();
    let topology = crate::app::project::topology(ctx, &manifest).ok();
    let report = crate::app::engine::status(ctx, &[]).await.ok();
    vec![
        (
            "fillers",
            format!(
                "{:?}",
                fillers
                    .filling(guard::CAPABILITY)
                    .map(|(one, _)| one.id.clone())
            ),
        ),
        (
            "project",
            format!(
                "{:?}",
                crate::project::placed_at(
                    &manifest,
                    register.installed(),
                    &crate::app::targets::chosen_fillers(ctx),
                    guard::CAPABILITY,
                )
            ),
        ),
        (
            "address",
            format!(
                "{:?}",
                topology
                    .as_ref()
                    .and_then(crate::topology::Topology::guard_on_media)
            ),
        ),
        (
            "pass",
            format!(
                "{:?}",
                crate::app::project::passing::readied(ctx, &manifest).await
            ),
        ),
        (
            "undecided",
            format!("{:?}", crate::app::keeping_out::undecided(&fillers)),
        ),
        (
            "status",
            format!("{:?}", report.map(|report| report.undecided)),
        ),
        (
            "way in",
            format!(
                "{:?}",
                crate::app::engine::way_in(ctx, &manifest, &[])
                    .map(|way| way.asked_at().to_owned())
            ),
        ),
        ("offered", format!("{first_party:?}")),
        (
            "panel",
            format!("{:?}", panel_of_the_server(&manifest, &register, &fillers)),
        ),
        (
            "browser",
            format!("{:?}", crate::screening::door::routed(ctx)),
        ),
        ("lacking", format!("{:?}", lacking(ctx).await)),
    ]
}

/// The stack this build carries, choosing its door to guard the streams.
fn choosing_its_door() -> crate::stack::Source {
    crate::stack::Source::Embedded(Box::leak(Box::new(crate::stack::Carried {
        manifest: Box::leak(
            format!(
                "{}\n[[wiring]]\nby = \"lemonfiber\"\nasks = \"stream.guard\"\n\
                 filled_by = \"door\"\nwhy = \"It is the one this stack brings\"\n",
                crate::stack::BUNDLED.manifest
            )
            .into_boxed_str(),
        ),
        files: crate::stack::BUNDLED.files,
    })))
}

/// A second guard beside the stack's own changes no reader's answer until it is chosen, and
/// every reader's then.
#[tokio::test]
async fn a_second_guard_beside_the_stacks_choice_moves_no_reader_until_it_is_chosen() {
    let mut ctx = household(
        "stacks-choice",
        Some("home.lan"),
        true,
        passing(Lifecycle::Running),
    );
    ctx.stack = choosing_its_door();
    let alone = read_of_the_guard(&ctx).await;
    let said = |read: &[(&'static str, String)], reader: &str| {
        read.iter()
            .find(|(one, _)| *one == reader)
            .map(|(_, said)| said.clone())
            .unwrap_or_default()
    };
    for reader in ["fillers", "project", "way in", "offered"] {
        assert!(said(&alone, reader).contains("door"), "{alone:?}");
    }
    assert!(said(&alone, "address").starts_with("Some"), "{alone:?}");
    assert!(said(&alone, "browser").starts_with("Ok"), "{alone:?}");
    assert!(said(&alone, "panel").starts_with("Some"), "{alone:?}");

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
    assert_eq!(read_of_the_guard(&ctx).await, alone);

    assert!(crate::config::store::set(
        &kept,
        crate::wiring::FILLS_KEY,
        "stream.guard=stream-guard"
    )
    .is_ok());
    let chosen = read_of_the_guard(&ctx).await;
    for reader in ["fillers", "project"] {
        assert!(said(&chosen, reader).contains("stream-guard"), "{chosen:?}");
    }
    assert_eq!(said(&chosen, "undecided"), "None");
}
