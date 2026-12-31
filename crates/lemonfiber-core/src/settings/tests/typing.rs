//! A credential typed over the one held, and what reads it.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::support::Recording;

use super::changing::{machine, running, Machine};
use super::reaching::{refused_as_unreached, registered, CROSSING};
use crate::credential::{Propagation, Reach};
use crate::error::Problem;
use crate::model::ConfigReport;
use crate::ports::process::Output;

const HELD: &str = "held-key";

const TYPED: &str = "typed-key";

/// What the engine answers, refusing with `why` where it does.
fn answer(why: &str) -> Output {
    Output {
        status: Some(i32::from(!why.is_empty())),
        stdout: String::new(),
        stderr: why.to_owned(),
    }
}

/// The secrets file the reader reads beneath `machine`.
fn file(machine: &Machine) -> PathBuf {
    machine.env.with_file_name("env").join("reader.env")
}

fn read(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// A machine whose reader runs on [`HELD`], with a service running inside its network where
/// `inside`.
fn reading(name: &str, inside: bool) -> Machine {
    let services: &[&str] = if inside {
        &["reader", "inner"]
    } else {
        &["reader"]
    };
    let machine = machine(&format!("typing-{name}"), running(services));
    registered(&machine, crate::test_support::a_trusted_crossing_reader());
    crate::test_support::recorded_as(&machine.env, CROSSING, HELD);
    assert!(crate::config::store::write(&file(&machine), &format!("SONARR_KEY={HELD}\n")).is_ok());
    if inside {
        assert!(std::fs::write(
            &machine.document,
            "services:\n  reader:\n    image: reader:1\n  inner:\n    image: inner:1\n    \
             network_mode: service:reader\n",
        )
        .is_ok());
    }
    machine
}

/// What entering [`TYPED`] over [`HELD`] on `machine` comes to, its engine answering `runner`.
async fn typed(machine: &mut Machine, runner: Recording) -> Result<ConfigReport, Box<Problem>> {
    machine.runner = Arc::new(runner);
    machine.ctx.seams.runner = machine.runner.clone();
    crate::app::configuring::set(
        &machine.ctx,
        crate::app::Setting::to(CROSSING, TYPED).agreed(true),
    )
    .await
}

fn stored(machine: &Machine) -> Option<String> {
    crate::app::targets::stored_secret(&machine.ctx, CROSSING)
}

/// Whether `service` is among `consumers` as not reached, saying `words`.
fn fell(consumers: &[Propagation], service: &str, words: &str) -> bool {
    consumers.iter().any(|one| {
        one.consumer == service
            && matches!(&one.reach, Reach::Failed { detail } if detail.contains(words))
    })
}

#[tokio::test(start_paused = true)]
async fn what_reads_a_typed_credential_stops_before_it_is_written_and_starts_on_it() {
    let mut machine = reading("ordered", false);
    let (stopping, starting) = (file(&machine), file(&machine));
    let runner = Recording::answering(Ok(answer("")))
        .on("stop", move || assert!(read(&stopping).contains(HELD)))
        .on("up", move || assert!(read(&starting).contains(TYPED)));

    let report = typed(&mut machine, runner).await;

    assert_eq!(stored(&machine).as_deref(), Some(TYPED));
    let reached: Vec<(String, Reach)> = report
        .map(|report| report.consumers)
        .unwrap_or_default()
        .into_iter()
        .map(|one| (one.consumer, one.reach))
        .collect();
    assert_eq!(
        reached,
        [
            ("reader".to_owned(), Reach::Updated),
            (
                "reader-worker".to_owned(),
                Reach::Pending {
                    detail: "lemonfiber up --service reader-worker".to_owned()
                }
            )
        ]
    );
    let asked: Vec<&str> = machine
        .runner
        .seen()
        .iter()
        .filter_map(|argv| {
            ["stop", "up"]
                .into_iter()
                .find(|word| argv.iter().any(|one| one == word))
        })
        .collect();
    assert_eq!(asked, ["stop", "up"]);
}

#[tokio::test]
async fn a_rehearsal_names_each_service_typing_a_credential_would_stop() {
    let mut machine = reading("rehearsed", true);
    machine.ctx.dry_run = true;

    let report = typed(&mut machine, Recording::answering(Ok(answer("")))).await;

    let said = report
        .ok()
        .and_then(|report| report.consequence)
        .unwrap_or_default();
    assert!(said.contains("stops inner, reader while"), "{said}");
    assert_eq!(stored(&machine).as_deref(), Some(HELD));
    assert!(machine.runner.seen().is_empty());
}

#[tokio::test(start_paused = true)]
async fn each_service_that_does_not_come_up_on_a_typed_credential_is_named() {
    let mut machine = reading("down", true);
    let runner = Recording::answering(Ok(answer(""))).but("up", answer("no room"));

    let consumers = typed(&mut machine, runner)
        .await
        .map(|report| report.consumers)
        .unwrap_or_default();

    for service in ["reader", "inner"] {
        let starts = format!("lemonfiber up --service {service} starts it");
        assert!(fell(&consumers, service, "no room"), "{consumers:?}");
        assert!(fell(&consumers, service, &starts), "{consumers:?}");
    }
    assert_eq!(stored(&machine).as_deref(), Some(TYPED));
}

#[tokio::test(start_paused = true)]
async fn a_credential_is_not_written_where_what_reads_it_will_not_stop() {
    let mut machine = reading("unstopped", false);
    let runner = Recording::answering(Ok(answer("")))
        .but("stop", answer("busy"))
        .but("up", answer("no room"));

    let report = typed(&mut machine, runner).await;

    let refusal = report
        .ok()
        .and_then(|report| report.review)
        .and_then(|review| review.refusal)
        .unwrap_or_default();
    assert!(
        refusal.contains("busy") && refusal.contains("reader: it did not come up again"),
        "{refusal}"
    );
    assert_eq!(stored(&machine).as_deref(), Some(HELD));
    assert!(read(&file(&machine)).contains(HELD));
}

#[tokio::test]
async fn a_credential_is_not_written_where_what_reads_it_could_not_start_again() {
    for rehearsed in [true, false] {
        let mut machine = reading("driveless", false);
        crate::test_support::drive_gone(&mut machine.ctx);
        machine.ctx.dry_run = rehearsed;

        let report = typed(&mut machine, Recording::answering(Ok(answer("")))).await;

        let refusal = report
            .ok()
            .and_then(|report| report.review)
            .and_then(|review| review.refusal)
            .unwrap_or_default();
        assert!(
            refusal.contains("/Volumes/media is not there"),
            "rehearsed {rehearsed}: {refusal}"
        );
        assert_eq!(stored(&machine).as_deref(), Some(HELD));
        assert!(read(&file(&machine)).contains(HELD));
        assert!(machine.runner.seen().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn a_file_that_cannot_be_written_is_refused_with_what_stayed_down() {
    let mut machine = reading("unwritten", false);
    let files = machine.env.with_file_name("env");
    let runner = Recording::answering(Ok(answer(""))).on("stop", move || {
        let _ = std::fs::remove_dir_all(&files);
        let _ = std::fs::write(&files, "not a directory");
    });

    let refused = typed(&mut machine, runner).await.err();

    assert!(
        refused
            .as_ref()
            .and_then(|problem| problem.detail.as_deref())
            .is_some_and(|said| said.contains("reader: it did not come up again")),
        "{refused:?}"
    );
    assert!(refused_as_unreached(refused));
}

#[tokio::test]
async fn a_credential_is_not_written_where_what_is_installed_cannot_be_read() {
    let mut machine = reading("unregistered", false);
    let register = machine.env.with_file_name(crate::config::paths::PLUGINS);
    assert!(std::fs::write(register, "{ not json").is_ok());

    let refused = typed(&mut machine, Recording::answering(Ok(answer("")))).await;

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(stored(&machine).as_deref(), Some(HELD));
}

/// What a changed setting starts again over a drive that goes meanwhile is said not to run, with
/// why.
#[tokio::test(start_paused = true)]
async fn a_reader_whose_drive_goes_as_it_starts_again_is_said_with_why() {
    let mut machine = reading("drive-going", false);
    let runner = crate::test_support::drive_going(&mut machine.ctx, "up");
    let services = ["reader".to_owned()];

    let started = crate::settings::restarting::restarted(&machine.ctx, &services);
    let why = Box::pin(started).await;

    assert!(runner.ran("up"));
    assert!(
        why.as_ref()
            .is_some_and(|why| why.contains("went away while services were starting")),
        "{why:?}"
    );
}
