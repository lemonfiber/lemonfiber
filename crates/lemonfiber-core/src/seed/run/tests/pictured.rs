//! The pictures a dashboard's page shows, given to it by a seed pass, and the entries of its
//! panel list naming them.

use lemonfiber_fixtures::support::{refused, spoke, Recording};

use super::super::showing::seed_page;
use super::*;
use crate::plugin::Installed;
use crate::test_support::egress::{fillers, recorded, restarts};

/// The dashboard, by its plugin and its service alike.
const PAGE: &str = "shower";

/// The dashboard's plugin, whose page says where its pictures are served from.
fn page() -> Installed {
    let mut plugin = crate::test_support::contracted(PAGE, PAGE, "dashboard.show");
    for placed in &mut plugin.services {
        placed.fields.pictures = Some("/app/public/icons".to_owned());
        placed.icon = Some("unheard-of.png".to_owned());
    }
    plugin
}

/// A machine with [`page`] installed, the engine running `running`, and its programs
/// answering as `runner` does.
fn machine(name: &str, running: &str, runner: &Arc<Recording>) -> Ctx {
    recorded(
        name,
        page(),
        running,
        Fake::by_path(Vec::new()),
        runner.clone(),
        true,
    )
}

/// What giving [`page`] its pictures on `ctx` comes to.
async fn given(ctx: &Ctx) -> Vec<State> {
    let installed = [page()];
    seed_page(ctx, &[], &installed, &fillers(ctx, &installed))
        .await
        .into_iter()
        .filter(|wiring| wiring.connection == "The dashboard's pictures")
        .map(|wiring| wiring.state)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_running_dashboard_given_other_pictures_is_started_again_once() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine("pictured-running", PAGE, &runner);

    let restarted = State::Restarted {
        service: PAGE.to_owned(),
        left: None,
    };
    assert_eq!(given(&ctx).await, [restarted]);
    assert_eq!(restarts(&runner), 1);
    assert_eq!(given(&ctx).await, [State::AlreadyWired]);
    assert_eq!(restarts(&runner), 1);
}

#[tokio::test(start_paused = true)]
async fn a_dashboard_that_does_not_run_is_given_its_pictures_and_started_by_nobody() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine("pictured-stopped", "another", &runner);

    assert_eq!(given(&ctx).await, [State::Wired]);
    assert_eq!(given(&ctx).await, [State::AlreadyWired]);
    assert_eq!(restarts(&runner), 0);
}

#[tokio::test(start_paused = true)]
async fn a_dashboard_that_would_not_start_again_is_tried_again_by_the_next_pass() {
    let refusing = Arc::new(Recording::answering(Ok(refused("the engine refused"))));
    let mut ctx = machine("pictured-refused", PAGE, &refusing);

    let states = given(&ctx).await;
    assert!(
        matches!(states.as_slice(), [State::Failed { detail }]
            if detail.contains("could not be started again")),
        "{states:?}"
    );

    let obeying = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = obeying.clone();
    assert!(matches!(
        given(&ctx).await.as_slice(),
        [State::Restarted { .. }]
    ));
    assert_eq!(restarts(&obeying), 1);
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_says_the_pictures_it_would_give_and_that_it_may_restart_the_dashboard() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = machine("pictured-rehearsed", PAGE, &runner);
    ctx.dry_run = true;

    let states = given(&ctx).await;

    assert!(
        matches!(states.as_slice(), [State::WouldWire { yours: None, ours: Some(ours) }]
            if ours.contains("pictures written") && ours.contains("shower may restart")),
        "{states:?}"
    );
    assert_eq!(restarts(&runner), 0);
}

#[tokio::test(start_paused = true)]
async fn a_dashboard_over_a_drive_that_is_gone_is_given_no_pictures_and_runs_on() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = machine("pictured-away", PAGE, &runner);
    crate::test_support::drive_gone(&mut ctx);

    assert!(given(&ctx).await.is_empty());
    assert_eq!(restarts(&runner), 0);
}

/// The panel list the dashboard was applied, as it was sent; empty where it was sent none.
fn applied(http: &Fake) -> String {
    http.requests()
        .iter()
        .find(|one| one.url.ends_with("/dashboard.show/v1/apply"))
        .and_then(|one| one.body.clone())
        .unwrap_or_default()
}

/// A dashboard showing nothing yet, taking whatever list it is applied.
fn showing_nothing() -> Arc<Fake> {
    Fake::by_path(vec![
        (
            "/lemonfiber/dashboard.show/v1/panels",
            Answer::reply(200, r#"{"groups":[],"widgets":[]}"#),
        ),
        (
            "/lemonfiber/dashboard.show/v1/apply",
            Answer::reply(204, ""),
        ),
    ])
}

#[tokio::test(start_paused = true)]
async fn an_entry_names_a_picture_the_dashboard_was_given() {
    let http = showing_nothing();
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = recorded("pictured-panels", page(), PAGE, http.clone(), runner, true);
    let installed = [page()];
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let fillers = fillers_trusting(
        Vec::new(),
        &installed,
        &directory,
        &crate::test_support::first_party(PAGE),
    );

    let wirings = seed_page(&ctx, &[], &installed, &fillers).await;

    assert_eq!(wirings.len(), 2, "{wirings:?}");
    let sent = applied(&http);
    assert!(sent.contains("generic.png"), "{sent}");
    assert!(!sent.contains("unheard-of.png"), "{sent}");
}

#[tokio::test(start_paused = true)]
async fn where_what_is_installed_cannot_be_read_neither_is_given_and_both_say_so() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine("pictured-unread", PAGE, &runner);
    let installed = [page()];
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let fillers = fillers_trusting(
        Vec::new(),
        &installed,
        &directory,
        &crate::test_support::first_party(PAGE),
    );
    let register = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(std::fs::write(register.unwrap_or_default(), "{").is_ok());

    let wirings = seed_page(&ctx, &[], &installed, &fillers).await;

    assert_eq!(wirings.len(), 2, "{wirings:?}");
    assert!(
        wirings
            .iter()
            .all(|wiring| matches!(wiring.state, State::Failed { .. })),
        "{wirings:?}"
    );
}

/// The dashboard as an earlier release installed it, saying nothing of pictures, its own
/// entry naming an icon from the sets its page asks for.
fn earlier() -> Installed {
    let mut plugin = page();
    for placed in &mut plugin.services {
        placed.fields.pictures = None;
        placed.icon = Some("mdi-television".to_owned());
    }
    plugin
}

#[tokio::test(start_paused = true)]
async fn a_dashboard_installed_before_pictures_keeps_running_and_shows_the_icons_it_showed() {
    let http = showing_nothing();
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = recorded(
        "pictured-earlier",
        earlier(),
        PAGE,
        http.clone(),
        runner.clone(),
        true,
    );
    let installed = [
        earlier(),
        crate::test_support::contracted("reader", "reader", "books.read"),
    ];
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let fillers = fillers_trusting(
        Vec::new(),
        &installed,
        &directory,
        &crate::test_support::first_party(PAGE),
    );
    let read = crate::app::plugins::read(&ctx);
    assert!(read.is_ok_and(|register| register.holds(PAGE).is_some()));

    let started =
        crate::app::project::picturing::renewed(&ctx, (&installed, None), &[], &[], |gone| gone)
            .await;
    let wirings = seed_page(&ctx, &[], &installed, &fillers).await;

    assert!(started.is_ok());
    assert!(
        matches!(wirings.as_slice(), [panels]
            if panels.connection == "The dashboard's panels" && panels.state == State::Wired),
        "{wirings:?}"
    );
    let sent = applied(&http);
    assert!(sent.contains("mdi-television"), "{sent}");
    assert!(sent.contains("reader.png"), "{sent}");
    assert!(!sent.contains("generic.png"), "{sent}");
    assert_eq!(restarts(&runner), 0);
    assert!(!directory.join("mounts").join(PAGE).exists());
}
