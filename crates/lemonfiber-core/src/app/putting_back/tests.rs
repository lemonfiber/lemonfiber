//! A reversal says each grant it ends or gives again in the shape every grant is said in,
//! and a stamp names one run.

use super::{would_reverse, Reversal};
use crate::credential::{Ended, Granted};
use crate::instant::Instant;
use crate::journal::{Action, Change, Kind, Undo};
use crate::plugin::Grant;
use crate::test_support::letting;

/// The grant of Sonarr's API key to the plugin `tdarr`, for what its service asks.
fn sonarr_key() -> Grant {
    Grant {
        credential: "SONARR_API_KEY".to_owned(),
        owner: crate::plugin::Owner::Service("sonarr".to_owned()),
        serves: "media.library".to_owned(),
        asks: Some("tdarr".to_owned()),
        at: None,
    }
}

/// Putting `grant` back for `plugin`: giving it again where `give`, ending it otherwise.
fn regrant(plugin: &str, grant: &Grant, give: bool) -> Undo {
    Undo {
        target: grant.credential.clone(),
        action: Action::Regrant {
            plugin: plugin.to_owned(),
            grant: grant.clone(),
            give,
        },
    }
}

/// An environment setting put back, which no grant is.
fn restored() -> Undo {
    Undo {
        target: ".env".to_owned(),
        action: Action::Restore {
            key: "PORT".to_owned(),
            value: Some("8080".to_owned()),
            wrote: "6881".to_owned(),
        },
    }
}

#[test]
fn a_reversal_says_each_grant_it_ends_and_each_it_gives_again() {
    let grant = sonarr_key();
    let crossed = Reversal {
        reversed: vec![
            restored(),
            regrant("tdarr", &grant, false),
            regrant("bazarr", &grant, true),
        ],
        ..Reversal::default()
    }
    .crossing();
    assert_eq!(crossed.ended, vec![Ended::of("tdarr", &grant)]);
    assert!(crossed.ended.iter().all(|one| one.held));
    assert_eq!(crossed.given, vec![Granted::of("bazarr", &grant)]);
}

#[test]
fn a_reversal_ending_no_grant_says_none() {
    let crossed = Reversal {
        reversed: vec![restored()],
        ..Reversal::default()
    }
    .crossing();
    assert!(crossed.ended.is_empty());
    assert!(crossed.given.is_empty());
}

#[test]
fn a_rehearsal_says_each_grant_it_would_end() {
    let grant = sonarr_key();
    let would = would_reverse(vec![regrant("tdarr", &grant, false)]);
    assert!(would.rehearsed);
    assert_eq!(would.ended, vec![Ended::of("tdarr", &grant)]);
}

/// The run named by a stamp every one of `operations` journalled a change under.
fn run_named(operations: &[&str]) -> Option<String> {
    let at = Instant::from_seconds(60);
    let changes: Vec<Change> = operations
        .iter()
        .map(|operation| Change {
            at,
            operation: (*operation).to_owned(),
            target: "/stack/mounts/komga".to_owned(),
            kind: Kind::Made {
                path: "/stack/mounts/komga".to_owned(),
            },
        })
        .collect();
    super::naming::operation_at(&changes, at).ok()
}

#[test]
fn a_stamp_a_run_shares_with_the_projects_upkeep_names_the_run() {
    let upkeep = crate::app::project::OPERATION;
    for (operations, named) in [
        (&["plugin komga", upkeep][..], Some("plugin komga")),
        (&[upkeep][..], Some(upkeep)),
        (&["plugin komga", "seed", upkeep][..], None),
        (&[][..], None),
    ] {
        assert_eq!(run_named(operations).as_deref(), named, "{operations:?}");
    }
}

/// A reversal that stopped the keys of a plugin still installed says so where its containers
/// stand, and beneath the refusal where it did not get through.
#[test]
fn a_plugin_still_installed_without_its_keys_is_said_unless_its_containers_came_off() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("undone-unkeyed");
    let env = scratch.join(".env");
    let mut ctx = crate::test_support::a_context().holding(scratch).build();
    ctx.settings.env_file = Some(env);
    let going = letting::a_renderer_let_through();
    letting::recorded(&ctx, going.clone());
    let told = |off, reversal| super::leaving::unkeyed(&ctx, (Some(&going), off), reversal);

    let stands = told(false, Ok(Reversal::default())).unwrap_or_default();
    assert!(
        matches!(stands.noted.as_slice(), [one] if one.target == letting::RENDERER_ADAPTER
            && one.because.why().contains("lemonfiber seed makes it one")),
        "{:?}",
        stands.noted
    );
    let off = told(true, Ok(Reversal::default())).unwrap_or_default();
    assert_eq!(off.noted, Vec::new());
    let refused = told(true, Err(Box::new(super::refused::nowhere_to_look()))).err();
    assert!(refused
        .and_then(|one| one.detail)
        .is_some_and(|said| said.contains(letting::RENDERER_ADAPTER)));
    let none = super::leaving::unkeyed(&ctx, (None, false), Ok(Reversal::default()));
    assert!(none.is_ok_and(|one| one.noted.is_empty()));

    letting::recorded(&ctx, crate::test_support::an_installed("other", Vec::new()));
    let gone = told(false, Ok(Reversal::default())).unwrap_or_default();
    assert_eq!(gone.noted, Vec::new());
}

/// An install whose plugin cannot be read is not undone: which keys it holds is not known.
#[test]
fn an_install_whose_plugin_cannot_be_read_is_not_undone() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("undone-unread");
    let env = scratch.join(".env");
    let mut ctx = crate::test_support::a_context().holding(scratch).build();
    ctx.settings.env_file = Some(env);
    let record = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(record, "{").is_ok());
    let made = Change {
        at: Instant::from_seconds(1),
        operation: "plugin charts".to_owned(),
        target: "config/charts".to_owned(),
        kind: Kind::Made {
            path: "config/charts".to_owned(),
        },
    };

    let standing = super::leaving::Containers::Standing;
    assert!(super::leaving::keyless(&ctx, &[&made], ("1", standing)).is_err());
}

/// The key the core keeps for the metrics renderer, where it keeps one.
fn renderer_key(at: &std::path::Path) -> Option<String> {
    std::fs::read(at)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|kept| kept.get("key")?.as_str().map(str::to_owned))
}

#[test]
fn a_reversal_takes_back_the_key_of_a_renderer_it_stops_and_no_other() {
    use crate::test_support::letting::{RENDERER, RENDERER_ADAPTER};
    let dir = lemonfiber_fixtures::scratch::Scratch::new("undone-renderer");
    let env = dir.join(".env");
    let record = env.with_file_name(crate::config::paths::METRICS_RENDERER);
    let mut ctx = crate::test_support::a_context().holding(dir).build();
    ctx.settings.env_file = Some(env);
    let run = |service: &str, running: bool| Undo {
        target: service.to_owned(),
        action: Action::Run {
            service: service.to_owned(),
            running,
        },
    };

    crate::test_support::letting::renderer_keyed(&record, RENDERER_ADAPTER);
    let others = [restored(), run(RENDERER_ADAPTER, true), run("gatus", false)];
    assert!(super::running::keyless(&ctx, &others).is_ok());
    assert_eq!(renderer_key(&record), Some("digest".to_owned()));
    let stopping = [run(RENDERER, false), run(RENDERER_ADAPTER, false)];
    assert!(super::running::keyless(&ctx, &stopping).is_ok());
    assert_eq!(renderer_key(&record), None);
    assert!(std::fs::write(&record, "{").is_ok());
    assert!(super::running::keyless(&ctx, &stopping).is_err());
}

#[test]
fn a_reversal_says_what_the_renderer_it_puts_back_is_without_until_a_seed() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("undone-unseeded");
    let env = dir.join(".env");
    let record = env.with_file_name(crate::config::paths::METRICS_RENDERER);
    let mut ctx = crate::test_support::a_context().holding(dir).build();
    ctx.settings.env_file = Some(env);
    let back = |target: &str, value: Option<&str>| Undo {
        target: target.to_owned(),
        action: Action::Restore {
            key: crate::wiring::FILLS_KEY.to_owned(),
            value: value.map(str::to_owned),
            wrote: "metrics.render=lines-adapter".to_owned(),
        },
    };
    let held = Some("indexer.search=prowlarr,metrics.render=grafana-adapter");

    let said = super::running::unkeyed(&ctx, &[restored(), back("metrics.render", held)]);
    assert!(
        matches!(said.as_slice(), [one] if one.target == "grafana-adapter"
            && one.because.why().contains("lemonfiber seed")),
        "{said:?}"
    );
    for silent in [back("indexer.search", held), back("metrics.render", None)] {
        assert_eq!(super::running::unkeyed(&ctx, &[silent]), Vec::new());
    }
    crate::test_support::letting::renderer_keyed(&record, "grafana-adapter");
    assert_eq!(renderer_key(&record), Some("digest".to_owned()));
    let holding = super::running::unkeyed(&ctx, &[back("metrics.render", held)]);
    assert_eq!(holding, Vec::new());
}

/// Undoing a stop starts the service again only over a data location that is there: one that
/// is not refuses the undo before it changes anything.
#[tokio::test(start_paused = true)]
async fn an_undo_that_starts_a_service_waits_for_the_data_location() {
    use crate::ports::filesystem::Presence;
    use std::sync::Arc;

    for (found, there) in [(Presence::Gone, false), (Presence::On(9), true)] {
        let runner = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
            crate::test_support::spoke(""),
        )));
        let held = lemonfiber_fixtures::scratch::Scratch::named(&format!("undo-over-{there}"));
        let paths = crate::config::paths::Paths::rooted(&held.join("config"), &held.join("data"));
        let ctx = crate::test_support::a_context()
            .runner(runner.clone())
            .settings(crate::config::Settings {
                env_file: Some(paths.env_file()),
                stack_dir: Some(paths.stack()),
                data_root: Some("/data".into()),
                ..crate::config::Settings::default()
            })
            .build()
            .with_volume(Arc::new(lemonfiber_fixtures::mounted::Drive::settling(
                vec![found],
            )));
        let at = Instant::from_seconds(60);
        let stopped = Change {
            at,
            operation: "watch".to_owned(),
            target: "jellyfin".to_owned(),
            kind: Kind::Ran {
                service: "jellyfin".to_owned(),
                running: false,
            },
        };
        assert!(crate::app::recover::journalled(&paths.journal(), &[stopped]).is_ok());

        let undone = super::undo(&ctx, Some(at), &super::Agreed::Unasked).await;

        let refused = undone.err().map(|problem| problem.code);
        let absent = Some(crate::error::codes::life::NO_DATA_LOCATION);
        assert_eq!(refused == absent, !there, "{refused:?}");
        assert_eq!(runner.ran("jellyfin"), there);
        let held = crate::app::recover::journal_at(&paths.journal());
        assert!(held.is_ok_and(|held| held.changes().len() == 1 + usize::from(there)));
    }
}
