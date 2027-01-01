//! What an update, the undo of one and putting one back that was cut off wait for before they
//! stop anything, and what they leave in step after them.

use std::sync::Arc;

use lemonfiber_fixtures::support::{Recording, Reporting, refused, spoke};

use super::super::{next, on, source, stack_of, updating};
use super::cut_off::stuck;
use super::keeping::{EARLIER, NEWER, archived, held, kept, machine};
use super::undoing::{last, moved};
use crate::app::Ctx;
use crate::app::plugins::aside;
use crate::app::plugins::tests::undo;
use crate::error::Problem;
use crate::error::codes::life::RUN_STILL_GOING;
use crate::ports::docker::{Health, Lifecycle};

/// `ctx` with the plugin on and a run of `once` that is going, and every command it runs.
fn beside(mut ctx: Ctx, once: &str) -> (Ctx, Arc<Recording>) {
    let run = Reporting::holding(&[once], Lifecycle::Running, Health::None).running_once();
    let on = Reporting::holding(&["kiosk"], Lifecycle::Running, Health::Healthy);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.engine = Arc::new(on.alongside(run));
    ctx.seams.runner = runner.clone();
    (ctx, runner)
}

/// Whether `refused` names a run of the plugin that goes on.
fn over_a_run(refused: Option<Box<Problem>>) -> bool {
    refused.is_some_and(|why| why.code == RUN_STILL_GOING && why.summary.contains("kiosk"))
}

/// Whether nothing was stopped, taken away or started.
fn untouched(runner: &Recording) -> bool {
    let acts = ["rm", "stop", "down", "up"];
    !runner
        .seen()
        .iter()
        .flatten()
        .any(|word| acts.contains(&word.as_str()))
}

/// Each of the three would copy or replace what a run of the plugin may be writing, so where
/// that run does not end nothing is stopped and nothing is put back.
#[tokio::test(start_paused = true)]
async fn nothing_of_a_plugin_is_replaced_under_a_run_of_it() {
    let at = source("waiting-update-next", &next());
    let (ctx, runner) = beside(machine("waiting-update").await, "kiosk");
    assert!(over_a_run(updating(&ctx, &at).await.err()));
    assert!(untouched(&runner), "{:?}", runner.seen());
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));

    let (ctx, runner) = beside(moved("waiting-undo").await, "kiosk");
    assert!(over_a_run(undo(&ctx, last(&ctx)).await.err()));
    assert!(untouched(&runner), "{:?}", runner.seen());
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));

    let (ctx, runner) = beside(archived(stuck("waiting-cut-off").await, |_| ()), "kiosk");
    assert!(over_a_run(aside::mended(&ctx).await.err()));
    assert!(untouched(&runner), "{:?}", runner.seen());
    assert_eq!(kept(&ctx), vec!["kiosk.coming"]);
}

/// A run of another service writes nothing of the plugin, so none of the three waits for it.
#[tokio::test]
async fn a_run_of_another_service_is_not_waited_for() {
    let at = source("waiting-other-next", &next());
    let (ctx, _) = beside(machine("waiting-other").await, "recyclarr");
    assert!(updating(&ctx, &at).await.is_ok());

    let (ctx, _) = beside(moved("waiting-other-undo").await, "recyclarr");
    assert!(undo(&ctx, last(&ctx)).await.is_ok());

    let (ctx, _) = beside(
        archived(stuck("waiting-other-cut").await, |_| ()),
        "recyclarr",
    );
    assert!(aside::mended(&ctx).await.is_ok());
}

/// What an undo starts a service from while only this machine may reach it goes with the next
/// act where the undo was cut off, and nothing else of the stack's directory does.
#[tokio::test]
async fn what_an_undo_that_was_cut_off_started_from_is_taken_away() {
    let ctx = archived(stuck("waiting-closed").await, |_| ());
    let stack = stack_of(&ctx);
    let ours = "# lemonfiber starts a service from this while it undoes an update, then removes it";
    let files = [
        (".lemonfiber-closed.yml", ours),
        ("1.lemonfiber-closed.yml", ours),
        ("2.lemonfiber-closed.yml", "# my own"),
        ("mine.lemonfiber-closed.yml", ours),
        ("closed.yml", ours),
    ];
    for (file, line) in files {
        assert!(std::fs::write(stack.join(file), format!("{line}\nservices: {{}}")).is_ok());
    }
    assert!(std::fs::create_dir(stack.join("3.lemonfiber-closed.yml")).is_ok());

    assert!(aside::mended(&ctx).await.is_ok());

    let left: Vec<&str> = files
        .into_iter()
        .map(|(file, _)| file)
        .chain(["3.lemonfiber-closed.yml"])
        .filter(|file| stack.join(file).exists())
        .collect();
    assert_eq!(
        left,
        vec![
            "2.lemonfiber-closed.yml",
            "mine.lemonfiber-closed.yml",
            "closed.yml",
            "3.lemonfiber-closed.yml"
        ]
    );
}

/// An undo brings the ports the proxy publishes in step with the version that came back, and
/// says it where they could not be.
#[tokio::test]
async fn an_undo_says_the_ports_it_could_not_renew() {
    for (name, busy) in [("waiting-ports", false), ("waiting-ports-busy", true)] {
        let mut ctx = moved(name).await;
        let runner = Recording::answering(Ok(spoke("")));
        ctx.seams.runner = if busy {
            Arc::new(runner.but("caddy", refused("the engine is busy")))
        } else {
            Arc::new(runner)
        };
        ctx.seams.engine =
            Arc::new(
                Reporting::holding(&["kiosk", "caddy"], Lifecycle::Running, Health::Healthy)
                    .labelled("caddy", Some("another entry"), &[]),
            );

        let undone = undo(&ctx, last(&ctx)).await;

        let steps: Vec<String> = undone
            .iter()
            .flat_map(|one| &one.unsettled)
            .map(|one| one.step.clone())
            .collect();
        assert_eq!(
            steps.contains(&"The ports caddy publishes".to_owned()),
            busy,
            "{undone:?}"
        );
        assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    }
}
