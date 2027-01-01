//! What an update finds before it moves anything.

use super::{CURATOR_BEHIND, Coming, Kept, Machine, asking, behind, ctx, curator_pin, reported};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::{Command, Ctx, Waiting, dispatch};
use lemonfiber_core::archive::{Archiving, Vault};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::error::codes::space::HALTED;
use lemonfiber_core::error::codes::update::UPDATE_MOVED;
use lemonfiber_core::platform::Environment;
use lemonfiber_core::ports::docker::Engine;
use lemonfiber_core::ports::filesystem::{FsKind, StorageFacts};
use lemonfiber_core::ports::process::Runner;
use lemonfiber_core::space::Room;
use lemonfiber_core::update::State;
use lemonfiber_core::update::run::{Asked, Underway};
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::SeedFs;

#[tokio::test]
async fn a_bare_run_names_both_versions_and_changes_nothing() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let report = reported(dispatch(asking(false, Waiting::Never), &context).await);

    let read = report.map(|report| {
        (
            report.state,
            report.confirmed,
            report.changes.len(),
            report
                .changes
                .first()
                .map(|change| (change.current.clone(), change.target.clone())),
        )
    });
    assert_eq!(
        read,
        Some((
            State::UpdatesAvailable,
            false,
            1,
            Some((CURATOR_BEHIND.to_owned(), curator_pin()))
        ))
    );
    assert_eq!(archive.written(), 0, "a bare run captured something");
    assert!(machine.started().is_empty(), "a bare run started something");
}

/// A stack with nothing to move asks the download clients nothing.
///
/// Going to two clients to establish that a stack already on its pins would
/// interrupt nothing is this command making work out of an answer of "nothing".
#[tokio::test]
async fn a_stack_on_every_pin_asks_the_download_clients_nothing() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = ctx(&machine, Vec::new(), &archive);

    let report = reported(dispatch(asking(false, Waiting::Never), &context).await);

    let read = report.map(|report| (report.state, report.in_flight.len(), report.confirmed));
    assert_eq!(read, Some((State::Current, 0, false)));
}

#[tokio::test]
async fn a_stack_already_on_its_pins_is_agreed_to_and_nothing_happens() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = ctx(&machine, Vec::new(), &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    let read = report.map(|report| (report.state, report.confirmed, report.backup));
    assert_eq!(read, Some((State::Current, true, None)));
    assert_eq!(archive.written(), 0, "nothing to move was captured anyway");
}

#[tokio::test]
async fn a_pin_older_than_what_is_running_is_reported_and_never_attempted() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    // Standing on a version later than the pin, which is the one step lemonfiber
    // refuses: the database has been through it, and the older binary opening it is
    // what does the damage.
    let context = ctx(&machine, behind(&[("sonarr", "9.0.0")]), &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    let read = report.map(|report| {
        (
            report.changes.first().map(|change| change.refused),
            report.applied.len(),
        )
    });
    assert_eq!(read, Some((Some(true), 0)));
    assert!(machine.started().is_empty(), "a refused step was taken");
}

/// A step no run takes stops nothing, so nothing is said to stop.
#[tokio::test]
async fn a_step_that_is_refused_is_not_said_to_stop_anything() {
    let machine = super::running(Machine::coming(Coming::Answering), &["jellyfin"]);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", "9.0.0")]), &archive);

    let report = reported(dispatch(asking(false, Waiting::Never), &context).await);

    assert!(
        report
            .as_ref()
            .is_some_and(|report| report.interrupts.is_empty() && !report.backs_up),
        "{report:?}"
    );
}

/// Where the engine says it keeps the images it pulls.
const ENGINE_ROOT: &str = "/var/lib/docker";

/// A context on a Linux machine whose engine keeps its images under [`ENGINE_ROOT`], on a
/// volume of a terabyte with `available` left, and whose curator stands behind its pin.
fn pulling_onto(machine: &Arc<Machine>, archive: &Arc<Kept>, available: u64) -> Ctx {
    lemonfiber_testing::a_context()
        .environment(Environment::LinuxNative)
        .runner(Arc::clone(machine) as Arc<dyn Runner>)
        .engine(Arc::clone(machine) as Arc<dyn Engine>)
        .filesystem(Arc::new(SeedFs::keyed(None).with_facts(StorageFacts {
            point: PathBuf::from(ENGINE_ROOT),
            kind: FsKind::classify("ext4"),
            removable: false,
            available,
            total: 1_000_000_000_000,
        })))
        .images(Pulled::keeping(
            behind(&[("sonarr", CURATOR_BEHIND)]),
            ENGINE_ROOT,
        ))
        .build()
        .with_http(Fake::silent())
        .with_archives(Archiving {
            paths: Paths::rooted(Path::new("/cfg"), Path::new("/data")),
            vault: Arc::clone(archive) as Arc<dyn Vault>,
        })
        .with_patience(Duration::ZERO)
}

#[tokio::test]
async fn a_full_engine_store_stops_the_run_before_anything_is_pulled() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = pulling_onto(&machine, &archive, 500);

    let refused = dispatch(asking(true, Waiting::Never), &context).await.err();

    assert_eq!(refused.map(|problem| problem.code), Some(HALTED));
    assert!(
        !machine
            .asked()
            .iter()
            .any(|argv| argv.iter().any(|word| word == "pull")),
        "a pull was started onto a full engine store: {:?}",
        machine.asked()
    );
    assert_eq!(
        archive.written(),
        0,
        "a run refused for room captured anyway"
    );
    assert!(
        machine.started().is_empty(),
        "a run refused for room started something"
    );
}

#[tokio::test]
async fn a_run_with_room_in_the_engine_store_says_what_it_measured_there() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = pulling_onto(&machine, &archive, 900_000_000_000);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    assert!(
        matches!(
            report.as_ref().and_then(|report| report.pulled_into.as_ref()),
            Some(Room::Measured { volume }) if volume.at == ENGINE_ROOT
        ),
        "{report:?}"
    );
}

#[tokio::test]
async fn a_run_whose_engine_store_nothing_could_measure_says_so_rather_than_that_it_fits() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    assert!(
        matches!(
            report
                .as_ref()
                .and_then(|report| report.pulled_into.as_ref()),
            Some(Room::Unverified { .. })
        ),
        "{report:?}"
    );
}

/// A yes given to an offer that no longer stands moves nothing.
#[tokio::test]
async fn a_run_answering_another_offer_is_refused_before_anything_stops() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);
    let asked = Command::Update(Asked {
        approved: Vec::new(),
        service: None,
        confirm: true,
        underway: Underway::Unsaid,
        offer: Some("another".to_owned()),
    });

    let refused = dispatch(asked, &context).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UPDATE_MOVED),
        "{refused:?}"
    );
    assert_eq!(archive.written(), 0);
    assert!(machine.asked().is_empty(), "{:?}", machine.asked());
}
