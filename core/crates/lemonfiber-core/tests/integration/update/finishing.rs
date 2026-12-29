//! What a finished run records, and what it waits for first.

use super::{
    asking, behind, curator_pin, recording, reported, Coming, Kept, Machine, CURATOR_BEHIND,
};
use lemonfiber_core::app::{dispatch, Command, Ctx, Waiting};
use lemonfiber_core::archive::{Archiving, Vault};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::{Protocols, Settings};
use lemonfiber_core::ports::docker::Engine;
use lemonfiber_core::ports::http::Http;
use lemonfiber_core::ports::process::Runner;
use lemonfiber_core::stack::Source;
use lemonfiber_core::update::run::{Asked, Underway};
use lemonfiber_core::update::State;
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_testing::torrent;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Moving a service from one pinned version to another is the largest change this
/// product makes to a machine, and it was the one the record said nothing about.
#[tokio::test]
async fn a_confirmed_run_records_what_it_moved_and_where_the_capture_went() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let (context, journal) = recording(&machine, &archive, "moved");

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);
    assert_eq!(
        report.map(|report| report.state),
        Some(State::Updated),
        "the run has to have worked for its record to be worth reading"
    );

    let written = std::fs::read_to_string(&journal).unwrap_or_default();
    for held in [
        r#""operation":"update""#.to_owned(),
        r#""target":"sonarr""#.to_owned(),
        r#""action":"pinned""#.to_owned(),
        format!(r#""previous":"{CURATOR_BEHIND}""#),
        format!(r#""current":"{}""#, curator_pin()),
    ] {
        assert!(written.contains(&held), "{held} is missing from {written}");
    }
    // Where to go instead, for the one reversal this cannot perform — named by path,
    // since the run that took the capture is the only thing that knows which it is.
    assert!(
        !written.contains(r#""backup":null"#),
        "the capture is not named: {written}"
    );
}

/// A private environment file, at a scratch path unique to this case so concurrent tests
/// do not share one.
fn env_at(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let dir = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("update-{name}"));
    dir.within(".env")
}

/// The same context, reaching the torrent client moved into its plugin over `http`, its
/// adapter running beside the stack until the run stops it.
fn transferring(
    machine: &Arc<Machine>,
    archive: &Arc<Kept>,
    http: Arc<dyn Http>,
    name: &str,
) -> Ctx {
    let machine = Arc::clone(machine).beside(Arc::new(torrent::running()));
    let env = env_at(name);
    let ctx = lemonfiber_testing::a_context()
        .runner(Arc::clone(&machine) as Arc<dyn Runner>)
        .engine(machine as Arc<dyn Engine>)
        .filesystem(Files::empty())
        .settings(Settings {
            protocols: Protocols::both(),
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .holding(env)
        .build()
        .with_images(Pulled::holding(behind(&[("sonarr", CURATOR_BEHIND)])))
        .with_http(http)
        .with_archives(Archiving {
            paths: Paths::rooted(Path::new("/cfg"), Path::new("/data")),
            vault: Arc::clone(archive) as Arc<dyn Vault>,
        })
        .with_patience(Duration::ZERO);
    torrent::moved_in(&ctx);
    ctx
}

/// A torrent client still working on something, answering the same way every time.
fn still_coming_down() -> Arc<Fake> {
    let (at, coming) = torrent::transfers(&[torrent::carrying()]);
    Fake::by_path_in_turn(vec![(at, vec![coming])])
}

#[tokio::test]
async fn a_run_that_would_interrupt_a_transfer_is_refused_rather_than_carried_out() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = transferring(&machine, &archive, still_coming_down(), "refused");

    let refused = dispatch(asking(true, Waiting::Never), &context).await;

    let code = refused.err().map(|problem| problem.code.to_string());
    assert_eq!(code.as_deref(), Some("UPDATE-3"));
    assert_eq!(archive.written(), 0, "the stack was captured anyway");
    assert!(machine.started().is_empty(), "a service was moved anyway");
}

/// A run told to interrupt goes ahead at once and names what it interrupted.
#[tokio::test(start_paused = true)]
async fn a_run_told_to_interrupt_goes_ahead_and_names_what_it_interrupted() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = transferring(&machine, &archive, still_coming_down(), "interrupted");
    let began = tokio::time::Instant::now();

    let asked = Command::Update(Asked {
        approved: Vec::new(),
        service: None,
        confirm: true,
        underway: Underway::Interrupted,
        offer: None,
    });
    let report = reported(dispatch(asked, &context).await);

    let read = report.map(|report| (report.state, report.in_flight, report.interrupted));
    assert!(
        matches!(&read, Some((State::Updated, coming, interrupted))
            if coming.is_empty()
                && matches!(interrupted.as_slice(), [one] if one.contains(torrent::CARRIED))),
        "{read:?}"
    );
    assert!(began.elapsed() < Duration::from_secs(10), "it waited");
}

#[tokio::test(start_paused = true)]
async fn a_run_asked_to_wait_lets_what_is_coming_down_finish_first() {
    // Coming down twice and finished on the third look: something to wait for, a look
    // with no news, and an end.
    let (at, coming) = torrent::transfers(&[torrent::carrying()]);
    let (_, finished) = torrent::transfers(&[torrent::finished()]);
    let http = Fake::by_path_in_turn(vec![(at, vec![coming.clone(), coming, finished])]);
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = transferring(&machine, &archive, http, "waited");

    let report = reported(dispatch(asking(true, Waiting::ForTheDownloads), &context).await);

    let read = report.map(|report| (report.state, report.in_flight.len(), report.left_stopped));
    assert_eq!(
        read,
        Some((State::Updated, 1, vec!["sonarr".to_owned()])),
        "the wait was taken, what it was waiting on is still named, and what did not run \
         before is stopped again"
    );
}

/// Every configuration directory and further mount source of the stack's services beneath
/// its project, as a machine that has started its stack before holds them.
fn mounted(context: &Ctx) {
    let Source::External(project) = context.stack else {
        return;
    };
    for service in context
        .stack
        .manifest()
        .map(|manifest| manifest.services)
        .unwrap_or_default()
    {
        assert!(std::fs::create_dir_all(project.join("config").join(&service.id)).is_ok());
        for mount in &service.mount {
            let at = project.join("mounts").join(&service.id).join(&mount.from);
            assert!(std::fs::create_dir_all(at).is_ok());
        }
    }
}

/// An update that moved a service and could not record it is said as that: it stands,
/// and it cannot be put back, which is what a run the record does not have is.
#[tokio::test]
async fn a_run_that_cannot_be_recorded_says_it_stands_unrecorded() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let (context, journal) = recording(&machine, &archive, "unrecorded");
    mounted(&context);
    let mut staging = journal.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    assert!(std::fs::create_dir_all(journal.with_file_name(staging).join("held")).is_ok());

    let refused = dispatch(asking(true, Waiting::Never), &context).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(lemonfiber_core::error::codes::undo::CANNOT_SUCCEED),
        "{refused:?}"
    );
    assert!(
        refused.is_some_and(|problem| problem.summary.contains("The update was done")),
        "the run was not said to stand"
    );
}
