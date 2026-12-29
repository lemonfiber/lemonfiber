//! A switch one half of which Compose fails: its report says which, and what runs then.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::{refused, spoke, Recording};

use super::sweeping::{machine_running, running};
use crate::app::{Command, Outcome};
use crate::model::{LifecycleReport, SwitchHalf};

/// A service of the form switched to that runs already.
const KEPT: &str = "caddy";

/// One of another form, which the switch stops.
const LEFT_BEHIND: &str = "qbittorrent";

/// What a switch to the library comes to where Compose fails `verb`, the engine going on to
/// say that what ran before it runs, and the commands it ran.
async fn failing(name: &str, verb: &str) -> (LifecycleReport, Arc<Recording>) {
    let runner =
        Arc::new(Recording::answering(Ok(spoke(""))).but(verb, refused("the engine is busy")));
    let (_dir, ctx) = machine_running(
        name,
        &Networked::none(),
        runner.clone(),
        running(&[KEPT, LEFT_BEHIND]),
    );
    let ctx = ctx.with_program(Proving::fencing());
    crate::test_support::adapted::parts_recorded(&ctx);
    let switch = Command::Switch {
        forms: vec!["library".to_owned()],
        offer: None,
    };
    match crate::app::dispatch(switch, &ctx).await {
        Ok(Outcome::Lifecycle(report)) => (*report, runner),
        other => unreachable!("a switch answers with its report, not {other:?}"),
    }
}

#[tokio::test]
async fn a_switch_whose_stop_failed_says_so_and_what_still_runs_and_starts_nothing() {
    let (report, runner) = failing("halfway-stop", "stop").await;

    assert_eq!(
        report.command_line,
        crate::shell::offered(&report.command).line
    );
    let switched = report.switched.unwrap_or_default();
    assert_eq!(
        switched.stop_command_line,
        switched
            .stop_command
            .as_deref()
            .and_then(|command| crate::shell::offered(command).line)
    );
    assert!(switched.stop_command_line.is_some());
    assert_eq!(report.status, Some(1));
    assert_eq!(switched.failed, Some(SwitchHalf::Stop));
    assert_eq!(switched.still_running, [LEFT_BEHIND]);
    assert!(
        switched.stopped.is_empty() && switched.started.is_empty(),
        "{switched:?}"
    );
    assert!(!switched.not_started.is_empty());
    assert!(!runner.ran("up"), "{:?}", runner.seen());
}

#[tokio::test]
async fn a_switch_whose_start_failed_says_so_and_what_it_had_stopped_and_what_did_not_come_up() {
    let (report, runner) = failing("halfway-start", "up").await;

    let switched = report.switched.unwrap_or_default();
    assert_eq!(report.status, Some(1));
    assert_eq!(switched.failed, Some(SwitchHalf::Start));
    assert_eq!(switched.stopped, [LEFT_BEHIND]);
    assert!(
        switched.started.is_empty() && switched.still_running.is_empty(),
        "{switched:?}"
    );
    assert!(!switched.not_started.is_empty());
    assert!(runner.ran("up"), "{:?}", runner.seen());
}
