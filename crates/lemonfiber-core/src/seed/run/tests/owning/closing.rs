//! A seed's claim that leaves its part held by nobody it trusts: stopped again, unless the
//! part's adapter says lemonfiber or somebody else holds it.

use lemonfiber_fixtures::support::{Keyed, Recording};

use super::*;
use crate::ports::process::Output;

/// A context reaching the claimer over `http`, its stack in `project`, running programs as
/// `runner` does.
fn closing_ctx(
    project: &std::path::Path,
    http: Arc<Fake>,
    runner: Arc<dyn crate::ports::process::Runner>,
) -> Ctx {
    let env = project.join(".env");
    assert!(std::fs::write(&env, "").is_ok());
    let ctx = crate::test_support::contracted_context(project, SERVICE, true)
        .settings(Settings {
            env_file: Some(env),
            ..Settings::default()
        })
        .runner(runner)
        .build()
        .with_http(http);
    minted_for_every_part(&ctx, MINTED);
    ctx
}

/// A runner every program it runs answers as done.
fn done() -> Arc<Recording> {
    Arc::new(Recording::answering(Ok(Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    })))
}

/// How the part stands after one seed over `http`, and what was run.
async fn seeded(name: &str, http: Arc<Fake>) -> (Vec<crate::seed::Wiring>, Vec<Vec<String>>) {
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let runner = done();
    let ctx = closing_ctx(&project, http, runner.clone());
    let wirings = owned_over(&project, &ctx).await;
    (wirings, runner.seen())
}

/// How the part stands after one seed of the project at `project`, run as `ctx` runs it.
async fn owned_over(project: &std::path::Path, ctx: &Ctx) -> Vec<crate::seed::Wiring> {
    super::super::super::owning::owned(
        ctx,
        &beside(project, &first_party(PLUGIN)),
        &[claimer()],
        &mut Baseline::new(),
    )
    .await
}

/// Whether any of `seen` stops the part.
fn stopped_the_part(seen: &[Vec<String>]) -> bool {
    seen.iter().any(|argv| {
        argv.iter().any(|word| word == "stop") && argv.iter().any(|word| word == SERVICE)
    })
}

#[tokio::test(start_paused = true)]
async fn a_claim_held_at_once_that_settles_open_stops_the_part_again() {
    let http = Fake::by_path(vec![(CLAIM, holding("open")), (OWNER, holding("open"))]);

    let (wirings, seen) = seeded("owning-closing-held-open", http).await;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state,
            crate::seed::State::Failed { detail }
                if detail.contains("lemonfiber does not hold it"))),
        "{wirings:?}"
    );
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_claim_taken_on_restart_that_leaves_the_part_open_stops_it_again() {
    let http = Fake::by_path(vec![
        (CLAIM, holding("on-restart")),
        (OWNER, holding("open")),
    ]);

    let (wirings, seen) = seeded("owning-closing-restarted-open", http).await;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state,
            crate::seed::State::Failed { detail }
                if detail.contains("lemonfiber does not hold it"))),
        "{wirings:?}"
    );
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_refused_claim_stops_a_part_nobody_holds_and_leaves_one_somebody_else_holds() {
    let http = Fake::by_path(vec![
        (CLAIM, Answer::reply(403, "no")),
        (OWNER, holding("open")),
    ]);

    let (wirings, seen) = seeded("owning-closing-refused-open", http).await;

    assert!(
        wirings
            .first()
            .is_some_and(|one| !matches!(one.state, crate::seed::State::Wired)),
        "{wirings:?}"
    );
    assert!(stopped_the_part(&seen), "{seen:?}");

    let http = Fake::by_path(vec![
        (CLAIM, Answer::reply(403, "no")),
        (OWNER, holding("theirs")),
    ]);

    let (wirings, seen) = seeded("owning-closing-refused-theirs", http).await;

    assert!(
        wirings
            .first()
            .is_some_and(|one| !matches!(one.state, crate::seed::State::Wired)),
        "{wirings:?}"
    );
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_stop_fails_is_said_still_running_and_why() {
    let http = Fake::by_path(vec![(CLAIM, holding("open")), (OWNER, holding("open"))]);
    let runner = Keyed::answering(
        vec![(
            "stop",
            Ok(Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "it would not stop".to_owned(),
            }),
        )],
        Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }),
    );

    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-closing-unstopped");
    let ctx = closing_ctx(&project, http, runner.clone());

    let wirings = owned_over(&project, &ctx).await;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state,
            crate::seed::State::Failed { detail }
                if detail.contains("so lemonfiber stops it again, which failed: "))),
        "{wirings:?}"
    );
    assert!(runner.ran("stop"), "{:?}", runner.seen());
}
