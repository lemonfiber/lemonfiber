//! The capture taken before anything moves.

use std::sync::Arc;

use super::{
    CURATOR_BEHIND, Coming, Kept, Machine, asking, behind, came_to, ctx, recording, reported,
    running,
};
use lemonfiber_core::app::{Waiting, dispatch};
use lemonfiber_core::config::{REACH_REGISTRY_KEY, Reaching};
use lemonfiber_core::error::codes::life::REGISTRY_REFUSED;
use lemonfiber_core::error::codes::stack::CONTAINER_NOT_RENEWED;
use lemonfiber_core::ports::process::Failure as RunFailure;
use lemonfiber_core::update::{Ending, Reversal, State};
use lemonfiber_fixtures::support::refused;

/// The curator's service moves and its move onto its plugin, on offer since it runs here,
/// is not taken: nothing answers its proofs, so the run did a part of what it was asked.
#[tokio::test]
async fn a_confirmed_run_captures_before_anything_opens_its_state_on_the_new_image() {
    let machine = running(Machine::coming(Coming::Answering), &["sonarr"]);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    let read = report.map(|report| {
        (
            report.state,
            report.backup.is_some(),
            came_to(&report.applied, "sonarr"),
            report.halted,
        )
    });
    assert_eq!(
        read,
        Some((
            State::Partial,
            true,
            Some((Ending::Updated, Reversal::Restore)),
            None
        ))
    );
    assert_eq!(archive.written(), 1);
    assert_eq!(machine.started(), vec!["sonarr".to_owned()]);
    // The capture took the whole stack down, so the run puts back what ran.
    assert!(
        machine.last().contains(&"--no-recreate".to_owned())
            && machine
                .last()
                .ends_with(&["--".to_owned(), "sonarr".to_owned()]),
        "the stack was left down: {:?}",
        machine.last()
    );
}

/// Every service the run stops for the capture is named by the reading before it.
#[tokio::test]
async fn what_the_capture_stops_is_named_before_it_is_agreed_to() {
    let machine = running(Machine::coming(Coming::Answering), &["jellyfin", "sonarr"]);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let read = reported(dispatch(asking(false, Waiting::Never), &context).await);
    let run = reported(dispatch(asking(true, Waiting::Never), &context).await);

    let named = |report: Option<lemonfiber_core::update::run::Report>| {
        report.map(|report| report.interrupts).unwrap_or_default()
    };
    let read = named(read);
    assert_eq!(read, ["jellyfin", "sonarr"]);
    assert_eq!(named(run), read);
    assert_eq!(archive.written(), 1);
}

/// The new images are fetched while everything is still running, so the stack is down
/// for the capture and the starts and not for the downloads as well.
#[tokio::test]
async fn the_images_are_fetched_before_anything_stops() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let (context, _) = recording(&machine, &archive, "fetched-first");

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    assert!(report.is_some_and(|report| report.state == State::Updated));
    let asked = machine.asked();
    let at = |word: &str| {
        asked
            .iter()
            .position(|argv| argv.iter().any(|one| one == word))
    };
    let (fetched, stopped) = (at("pull"), at("stop"));
    assert!(
        fetched.is_some() && fetched < stopped,
        "the fetch did not come before the stop: {asked:?}"
    );
    assert!(
        fetched
            .and_then(|at| asked.get(at))
            .is_some_and(|argv| argv.ends_with(&["--".to_owned(), "sonarr".to_owned()])),
        "the fetch was not aimed at what the run moves: {asked:?}"
    );
}

/// What `machine` was asked that carries one of `words`.
fn carrying(machine: &Machine, words: &[&str]) -> usize {
    machine
        .asked()
        .iter()
        .filter(|argv| argv.iter().any(|word| words.contains(&word.as_str())))
        .count()
}

/// A download that failed in passing is tried again while everything is still running, and the
/// run goes on once it came.
#[tokio::test(start_paused = true)]
async fn a_fetch_that_failed_in_passing_is_tried_again_before_anything_stops() {
    let failing = refused(
        " Image lscr.io/linuxserver/sonarr@sha256:9e1d Pulling \nfailed to copy: httpReadSeeker: failed open: unexpected status from GET request to https://lscr.io/v2/linuxserver/sonarr/blobs/sha256:cd29: 502 Bad Gateway",
    );
    let machine = Machine::coming(Coming::Answering).failing_the_fetch(Ok(failing));
    let archive = Kept::writing(true);
    let (context, _) = recording(&machine, &archive, "fetched-again");

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    assert_eq!(
        report.and_then(|report| came_to(&report.applied, "sonarr")),
        Some((Ending::Updated, Reversal::Restore))
    );
    let asked = machine.asked();
    let fetches: Vec<usize> = (0..asked.len())
        .filter(|at| {
            asked
                .get(*at)
                .is_some_and(|argv| argv.iter().any(|one| one == "pull"))
        })
        .collect();
    let stopped = asked
        .iter()
        .position(|argv| argv.iter().any(|one| one == "stop"));
    assert_eq!(fetches.len(), 2, "{asked:?}");
    assert!(fetches.last().copied() < stopped, "{asked:?}");
}

/// An image that cannot be fetched refuses the run with nothing stopped, captured or moved,
/// where a registry refused it and where fetching is switched off.
#[tokio::test]
async fn a_run_whose_image_cannot_be_fetched_stops_nothing() {
    for (name, allowed, code, fetches) in [
        ("fetch-refused", true, CONTAINER_NOT_RENEWED, 1),
        ("fetch-switched-off", false, REGISTRY_REFUSED, 0),
    ] {
        let machine =
            Machine::coming(Coming::Answering).failing_the_fetch(Ok(refused("manifest unknown")));
        let archive = Kept::writing(true);
        let (mut context, journal) = recording(&machine, &archive, name);
        if !allowed {
            context.settings.reaching = Reaching::without(REACH_REGISTRY_KEY);
        }

        let problem = dispatch(asking(true, Waiting::Never), &context).await.err();

        assert_eq!(problem.map(|one| one.code), Some(code), "{name}");
        assert_eq!(carrying(&machine, &["pull"]), fetches, "{name}");
        assert_eq!(
            carrying(&machine, &["stop", "rm", "up", "down"]),
            0,
            "{name}"
        );
        assert_eq!(archive.written(), 0, "{name}");
        let recorded = std::fs::read_to_string(&journal).unwrap_or_default();
        assert!(!recorded.contains("\"pinned\""), "{name}: {recorded}");
    }
}

#[tokio::test]
async fn a_capture_that_will_not_write_stops_the_run_before_anything_moves() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(false);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let refused = dispatch(asking(true, Waiting::Never), &context).await;

    assert!(refused.is_err(), "the update went ahead without a backup");
    assert!(
        machine.started().is_empty(),
        "a service was started with no archive to go back to"
    );
}

/// A backup that is not made changes nothing: what was stopped for it is started again by
/// name before the refusal, which says that everything runs and carries why.
#[tokio::test]
async fn a_backup_that_is_not_made_leaves_everything_running_as_before() {
    let machine = running(Machine::coming(Coming::Answering), &["sonarr"]);
    let archive = Kept::writing(false);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let refused = dispatch(asking(true, Waiting::Never), &context).await;

    let problem = refused.err();
    assert_eq!(
        problem.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("UPDATE-6"),
        "{problem:?}"
    );
    assert!(
        problem
            .as_ref()
            .is_some_and(|one| one.summary.contains("runs as before") && one.cause.is_some())
    );
    assert_eq!(machine.started(), vec!["sonarr".to_owned()]);
    assert!(
        machine.last().contains(&"--no-recreate".to_owned()),
        "{:?}",
        machine.last()
    );
}

/// Only where that start fails too does the refusal name what is down and what starts it.
#[tokio::test]
async fn a_backup_that_is_not_made_names_what_would_not_start_again() {
    let machine = Machine::coming(Coming::Answering).refusing(Err(RunFailure::NotFound {
        program: "docker".to_owned(),
    }));
    let machine = running(machine, &["sonarr"]);
    let archive = Kept::writing(false);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let refused = dispatch(asking(true, Waiting::Never), &context).await;

    let problem = refused.err();
    assert_eq!(
        problem.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("UPDATE-4"),
        "{problem:?}"
    );
    assert!(problem.as_ref().is_some_and(|one| {
        one.summary.ends_with(": sonarr")
            && one.cause.is_some()
            && one
                .remedies
                .iter()
                .any(|remedy| remedy.detail.as_deref() == Some("lemonfiber up"))
    }));
}

/// A run where every step succeeded and the stack would not come back afterwards.
///
/// The update is done and there is nothing here to roll back. Reporting it as a
/// failure is what would have an operator reverse a database migration that worked,
/// which is the one move this whole feature exists to make unnecessary — so the
/// report survives, and where the stack was left is said in it.
#[tokio::test]
async fn a_stack_that_will_not_come_back_does_not_undo_the_update_it_reports() {
    let machine =
        Machine::coming(Coming::Answering).refusing_to_bring_it_back(Err(RunFailure::NotFound {
            program: "docker".to_owned(),
        }));
    let machine = running(machine, &["sonarr"]);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    let read = report.as_ref().map(|report| report.state);
    assert_eq!(
        read,
        Some(State::Updated),
        "a run whose every step succeeded was reported as the update failing"
    );
    assert_eq!(
        machine.started(),
        vec!["sonarr".to_owned()],
        "the service moved and answered its probe"
    );
    assert!(
        report
            .as_ref()
            .and_then(|report| report.backup.as_ref())
            .is_some(),
        "the backup taken before anything moved was dropped with the error"
    );
    let halted = report.and_then(|report| report.halted);
    assert!(
        halted
            .as_deref()
            .is_some_and(|why| why.contains("lemonfiber up")),
        "nothing said the stack is down or how to bring it back: {halted:?}"
    );
}

#[tokio::test]
async fn a_stack_that_will_not_come_down_is_never_captured_and_never_moved() {
    // The capture is refused while anything might be writing, so a stop that could
    // not even be run is the end of the run rather than something to go on past.
    let machine =
        Machine::coming(Coming::Answering).refusing_the_stack(Err(RunFailure::NotFound {
            program: "docker".to_owned(),
        }));
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let refused = dispatch(asking(true, Waiting::Never), &context).await;

    assert!(
        refused.is_err(),
        "the run went on over a stack it could not stop"
    );
    assert_eq!(
        archive.written(),
        0,
        "a stack that never stopped was captured"
    );
    assert!(machine.started().is_empty(), "a service was moved anyway");
}

/// A stack that was stopped stays stopped: the service that moved runs for as long as it
/// takes to prove it, is stopped again and named, and nothing else is ever started.
#[tokio::test]
async fn a_stopped_stack_is_updated_and_left_stopped() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    assert_eq!(
        report.map(|report| (report.state, report.left_stopped, report.halted)),
        Some((State::Updated, vec!["sonarr".to_owned()], None))
    );
    assert!(machine.started().is_empty(), "{:?}", machine.asked());
    assert!(
        machine
            .asked()
            .iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .all(|argv| argv.ends_with(&["--".to_owned(), "sonarr".to_owned()])),
        "{:?}",
        machine.asked()
    );
}

/// The update holds the stack from before its first stop, so the backup it takes on the
/// way must not ask for the stack a second time and wait for the run it is part of.
#[tokio::test(start_paused = true)]
async fn an_update_takes_its_backup_on_the_stack_it_holds_already() {
    let files = Arc::new(lemonfiber_fixtures::remembering::Remembering::default());
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let (context, journal) = recording(&machine, &archive, "held-once");
    let context =
        context.with_filesystem(Arc::clone(&files) as Arc<dyn lemonfiber_core::ports::FileSystem>);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    assert_eq!(report.map(|report| report.state), Some(State::Updated));
    assert_eq!(archive.written(), 1);
    let lock = journal.with_file_name(lemonfiber_core::app::LOCKFILE);
    assert_eq!(files.at(&lock), None, "and gives the stack back");
}
