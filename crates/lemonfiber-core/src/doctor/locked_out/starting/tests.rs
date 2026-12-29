use std::sync::Arc;

use lemonfiber_fixtures::support::{refused, spoke, Recording};

use super::Running;
use crate::app::Ctx;
use crate::doctor::locked_out::Service;
use crate::ports::process::Output;
use crate::test_support::guards::{with_decline, Decline, DECLINE};
use crate::test_support::Holds as _;

/// A machine whose stack is written at a project of its own, with what its engine answered for
/// the fence of the decline service kept there, running programs as `ran` says.
fn machine(ran: Output) -> (Ctx, Arc<Recording>) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("starting-decline");
    let runner = Arc::new(Recording::answering(Ok(ran)));
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::unguarded_embedded())
        .runner(runner.clone())
        .build();
    ctx.settings.stack_dir = Some(scratch.to_path_buf());
    ctx.settings.env_file = Some(scratch.join(".env"));
    let installed = DECLINE.installed();
    assert!(installed.is_some(), "the bundle pins the decline service");
    crate::test_support::fencing::kept_for(&ctx, &scratch, installed.as_slice());
    (ctx.holding(scratch), runner)
}

#[tokio::test]
async fn the_service_that_answers_invitations_is_the_one_started_again() {
    let (ctx, runner) = machine(spoke(""));
    let running = Running(DECLINE.reaching(ctx));

    assert_eq!(running.started_again().await, Ok(()));

    let restarted: Vec<Option<String>> = runner
        .seen()
        .iter()
        .filter(|argv| argv.iter().any(|word| word == "restart"))
        .map(|argv| argv.last().cloned())
        .collect();
    assert_eq!(restarted, vec![Some("decline".to_owned())]);
}

#[tokio::test]
async fn why_it_did_not_start_is_said_in_the_engines_words() {
    let (ctx, _) = machine(refused("no such image"));

    let started = Running(DECLINE.reaching(ctx)).started_again().await;

    assert!(started.is_err_and(|why| why.contains("no such image")));
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_and_one_without_the_service_start_nothing() {
    let (ctx, runner) = machine(spoke(""));
    let unread = Ctx {
        stack: crate::test_support::nowhere(),
        ..ctx.clone()
    };

    assert!(Running(unread).started_again().await.is_err());
    assert!(Running(ctx).started_again().await.is_err());
    assert_eq!(runner.seen().len(), 0);
}

#[tokio::test]
async fn the_service_is_reached_where_it_answers() {
    let (ctx, _) = machine(spoke(""));

    assert!(Running(ctx.clone()).reached().await.is_none());
    let reached = with_decline(ctx, &Arc::new(Decline::default()));
    assert!(Running(reached).reached().await.is_some());
}
