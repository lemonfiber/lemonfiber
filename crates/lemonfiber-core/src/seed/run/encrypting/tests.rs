use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Recording;

use super::{made_before_start, pins, seed_internal_tls};
use crate::app::targets::MediaServer;
use crate::app::Ctx;
use crate::certificate::internal;
use crate::ports::process::Output;
use crate::seed::State;
use crate::test_support::media;

/// A machine with the media server moved into its plugin, its stack written at a project
/// of its own, answering as `http` does and running programs as `runner` does.
fn machine(name: &str, http: Arc<Fake>, runner: Arc<Recording>) -> (Ctx, std::path::PathBuf) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let project = scratch.path().to_path_buf();
    std::mem::forget(scratch);
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .runner(runner)
        .build()
        .with_http(http);
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(project.join(".env"));
    let ctx = media::reaching(ctx);
    (ctx, project)
}

/// The media server as the stack written at `project` holds it.
fn server(ctx: &Ctx) -> Option<MediaServer> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    crate::app::targets::hosted(ctx, &manifest)
}

fn ran(status: i32) -> Arc<Recording> {
    Arc::new(Recording::answering(Ok(Output {
        status: Some(status),
        stdout: String::new(),
        stderr: "no such service".to_owned(),
    })))
}

/// A media server answering `serve_tls` with `answer`, saying it is ready, and its
/// declaration.
fn serving(answer: Answer) -> Arc<Fake> {
    Fake::by_path(vec![
        (media::serve("serve_tls"), answer),
        (
            media::serve("declared"),
            media::answered(&lemonfiber_fixtures::declaring::enforceable()),
        ),
        ("/lemonfiber/adapter/v1/ready", Answer::reply(200, "true")),
    ])
}

/// Where `serve_tls` was asked to serve from, each time it was asked.
fn handed(http: &Fake) -> Vec<serde_json::Value> {
    media::served(&http.requests(), "serve_tls")
        .into_iter()
        .filter_map(|asked| asked.get("path").cloned())
        .collect()
}

#[tokio::test]
async fn the_certificate_is_made_before_the_stack_starts_and_is_what_holders_are_handed() {
    let (ctx, project) = machine("encrypting-made", serving(media::taken()), ran(0));
    let server = server(&ctx);
    let Some(server) = server else {
        unreachable!("the moved media server is hosted");
    };
    assert_eq!(
        pins(&ctx, &server),
        Ok(Vec::<String>::new()),
        "none is made yet"
    );

    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let Some(manifest) = manifest else {
        unreachable!("the stack reads");
    };
    made_before_start(&ctx, &manifest);
    let config = server.served.confined_to.clone().unwrap_or_default();
    assert!(config.starts_with(&project), "{}", config.display());
    let kept = internal::kept(&lemonfiber_adapters::Disk, &config)
        .ok()
        .flatten();
    assert!(kept.is_some(), "{}", config.display());
    assert_eq!(
        pins(&ctx, &server),
        Ok(kept.map(|kept| vec![kept.fingerprint]).unwrap_or_default())
    );

    let again = internal::kept(&lemonfiber_adapters::Disk, &config)
        .ok()
        .flatten();
    made_before_start(&ctx, &manifest);
    assert_eq!(
        internal::kept(&lemonfiber_adapters::Disk, &config)
            .ok()
            .flatten(),
        again,
        "it is made once"
    );
}

#[tokio::test(start_paused = true)]
async fn a_server_serving_it_already_is_left_running() {
    let http = serving(media::taken());
    let runner = ran(0);
    let (ctx, _) = machine("encrypting-now", http.clone(), runner.clone());
    let wiring = seed_internal_tls(&ctx, server(&ctx).as_ref()).await;
    assert_eq!(wiring.map(|one| one.state), Some(State::AlreadyWired));
    assert_eq!(
        handed(&http),
        vec![serde_json::json!("/config/lemonfiber/internal.p12")]
    );
    let kept = server(&ctx)
        .and_then(|server| pins(&ctx, &server).ok())
        .unwrap_or_default();
    assert_eq!(kept.len(), 1, "the certificate is made where none is kept");
    assert_eq!(
        media::served(&http.requests(), "serve_tls")
            .into_iter()
            .filter_map(|asked| asked.get("pin").cloned())
            .collect::<Vec<_>>(),
        kept.into_iter()
            .map(serde_json::Value::from)
            .collect::<Vec<_>>(),
        "it is handed the SHA-256 of the certificate it serves"
    );
    assert!(!runner.ran("restart"));
}

#[test]
fn a_certificate_not_made_out_to_the_media_server_is_replaced_before_the_stack_starts() {
    let (ctx, _) = machine("encrypting-misnamed", serving(media::taken()), ran(0));
    let found = server(&ctx);
    let config = found
        .as_ref()
        .and_then(|server| server.served.confined_to.clone())
        .unwrap_or_default();
    let Ok(misnamed) = internal::made_for("emby") else {
        unreachable!("a certificate is made");
    };
    assert_eq!(
        internal::written(&lemonfiber_adapters::Disk, &config, &misnamed),
        Ok(())
    );
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let Some(manifest) = manifest else {
        unreachable!("the stack reads");
    };

    made_before_start(&ctx, &manifest);

    let kept = internal::replacing(&lemonfiber_adapters::Disk, &config).unwrap_or_default();
    assert_eq!(
        kept.current,
        Some(misnamed.clone()),
        "the one in force stays"
    );
    assert!(
        kept.next.is_some_and(|next| next.made_out_to("jellyfin")),
        "a replacement made out to the media server waits for every holder"
    );
    let handed = found.map(|server| pins(&ctx, &server));
    assert!(handed.is_some_and(|handed| handed.is_ok_and(|handed| handed.len() == 2)));

    let _ = std::fs::write(config.join(internal::NEXT), "not a certificate");
    let unread = server(&ctx).map(|server| pins(&ctx, &server));
    assert!(unread.is_some_and(|pins| pins.is_err_and(|why| why.contains("keeps what it holds"))));
}

#[tokio::test(start_paused = true)]
async fn a_certificate_that_cannot_be_kept_is_said_and_nothing_is_served() {
    let http = serving(media::taken());
    let (ctx, _) = machine("encrypting-unkept", http.clone(), ran(0));
    let found = server(&ctx);
    let config = found
        .as_ref()
        .and_then(|server| server.served.confined_to.clone())
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(config.join("lemonfiber"));
    let _ = std::fs::write(internal::path(&config), "not a certificate");
    let wiring = seed_internal_tls(&ctx, found.as_ref()).await;
    assert!(matches!(
        wiring.map(|one| one.state),
        Some(State::Failed { detail }) if detail.contains("does not read")
    ));

    let unconfined = found.map(|mut server| {
        server.served.confined_to = None;
        server
    });
    let wiring = seed_internal_tls(&ctx, unconfined.as_ref()).await;
    assert!(matches!(
        wiring.map(|one| one.state),
        Some(State::Failed { detail }) if detail.contains("no configuration directory")
    ));
    assert!(handed(&http).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_server_serving_it_only_once_it_restarts_is_started_again_and_waited_for() {
    let http = serving(Answer::reply(205, ""));
    let runner = ran(0);
    let (ctx, _) = machine("encrypting-restart", http.clone(), runner.clone());
    let wiring = seed_internal_tls(&ctx, server(&ctx).as_ref()).await;
    assert_eq!(
        wiring.map(|one| one.state),
        Some(State::Restarted {
            service: "jellyfin".to_owned(),
            left: None,
        })
    );
    let restarted: Vec<Vec<String>> = runner
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "restart"))
        .collect();
    assert_eq!(restarted.len(), 1, "{restarted:?}");
    assert!(restarted
        .first()
        .is_some_and(|argv| argv.last().map(String::as_str) == Some("jellyfin")));
    assert!(
        http.asked_for("/lemonfiber/adapter/v1/ready"),
        "nothing else is asked of it until it says it is ready"
    );

    let failing = ran(1);
    let (ctx, _) = machine(
        "encrypting-restart-failed",
        serving(Answer::reply(205, "")),
        failing,
    );
    let wiring = seed_internal_tls(&ctx, server(&ctx).as_ref()).await;
    assert!(matches!(
        wiring.map(|one| one.state),
        Some(State::Failed { detail }) if detail.contains("no such service")
    ),);
}

#[tokio::test(start_paused = true)]
async fn a_server_serving_no_internal_port_is_unmatched_and_a_rehearsal_writes_nothing() {
    let unsupported = serving(Answer::served(
        500,
        crate::ports::http::PROBLEM,
        r#"{"type": "unsupported", "detail": "no internal port"}"#,
    ));
    let (ctx, _) = machine("encrypting-unsupported", unsupported, ran(0));
    let wiring = seed_internal_tls(&ctx, server(&ctx).as_ref()).await;
    assert!(matches!(
        wiring.map(|one| one.state),
        Some(State::Unmatched { .. })
    ));

    let http = serving(media::taken());
    let (mut ctx, _) = machine("encrypting-rehearsed", http.clone(), ran(0));
    ctx.dry_run = true;
    let wiring = seed_internal_tls(&ctx, server(&ctx).as_ref()).await;
    assert!(matches!(
        wiring.map(|one| one.state),
        Some(State::WouldWire { ours: Some(said), .. })
            if said.contains("lemonfiber/internal.p12") && said.ends_with("may restart to take it up")
    ));
    assert!(handed(&http).is_empty());
}

#[tokio::test(start_paused = true)]
async fn without_an_administrator_or_a_media_server_nothing_is_asked() {
    let http = serving(media::taken());
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("encrypting-unadministered");
    let mut ctx = crate::test_support::a_context()
        .build()
        .with_http(http.clone());
    ctx.settings.stack_dir = Some(scratch.path().to_path_buf());
    ctx.settings.env_file = Some(scratch.path().join(".env"));
    media::moved_in(&ctx);
    let found = server(&ctx);
    assert!(found.is_some(), "the moved media server is hosted");
    assert_eq!(seed_internal_tls(&ctx, found.as_ref()).await, None);
    ctx.dry_run = true;
    assert!(matches!(
        seed_internal_tls(&ctx, found.as_ref())
            .await
            .map(|one| one.state),
        Some(State::WouldWire { yours: None, .. })
    ));
    assert_eq!(seed_internal_tls(&ctx, None).await, None);
    let bundled = found.map(|mut server| {
        server.served.config_at = None;
        server
    });
    assert_eq!(seed_internal_tls(&ctx, bundled.as_ref()).await, None);
    assert!(handed(&http).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_restart_that_cannot_be_run_or_placed_is_said_and_nothing_is_made_without_a_stack() {
    let unrun = Arc::new(Recording::answering(Err(
        crate::ports::process::Failure::NotFound {
            program: "docker".to_owned(),
        },
    )));
    let (ctx, _) = machine("encrypting-unrun", serving(Answer::reply(205, "")), unrun);
    let wiring = seed_internal_tls(&ctx, server(&ctx).as_ref()).await;
    assert!(matches!(
        wiring.map(|one| one.state),
        Some(State::Failed { detail }) if detail.contains("docker")
    ),);

    let (mut ctx, _) = machine(
        "encrypting-unplaced",
        serving(Answer::reply(205, "")),
        ran(0),
    );
    let found = server(&ctx);
    ctx.settings.stack_dir = None;
    let Some(found) = found else {
        unreachable!("the moved media server is hosted");
    };
    let unplaced = super::restarted(&ctx, &found).await;
    assert!(
        unplaced
            .as_ref()
            .is_err_and(|why| why.contains("is not a service of the stack written to disk")),
        "{unplaced:?}"
    );

    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let Some(manifest) = manifest else {
        unreachable!("the stack reads");
    };
    made_before_start(&ctx, &manifest);
    assert!(
        server(&ctx).is_some_and(|server| server.served.confined_to.is_none()
            && pins(&ctx, &server).is_ok_and(|pins| pins.is_empty()))
    );
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_server_over_a_linked_directory_is_not_started_again() {
    let runner = ran(0);
    let (ctx, project) = machine(
        "encrypting-linked",
        serving(Answer::reply(205, "")),
        runner.clone(),
    );
    let _ = std::fs::write(
        project.join(crate::project::FILE),
        "services:\n  navidrome:\n    volumes:\n      - ./config/navidrome:/config\n",
    );
    lemonfiber_fixtures::scratch::linked_away(&project, "navidrome");

    let wiring = seed_internal_tls(&ctx, server(&ctx).as_ref()).await;

    assert!(matches!(
        wiring.map(|one| one.state),
        Some(State::Failed { detail }) if detail.contains("reached through a link")
    ));
    assert!(!runner.ran("restart"));
}

#[tokio::test(start_paused = true)]
async fn a_server_that_could_not_start_again_is_not_told_to_serve_another_certificate() {
    let http = serving(media::taken());
    let (mut ctx, _) = machine("encrypting-away", Arc::clone(&http), ran(0));
    crate::test_support::drive_gone(&mut ctx);
    let server = server(&ctx);

    let wiring = seed_internal_tls(&ctx, server.as_ref()).await;

    assert!(
        wiring
            .as_ref()
            .is_some_and(|one| crate::test_support::left_for_the_drive(&one.state)),
        "{wiring:?}"
    );
    assert!(handed(&http).is_empty());
}
