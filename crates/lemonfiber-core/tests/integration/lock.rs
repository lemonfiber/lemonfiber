//! One lifecycle operation on a stack at a time.
//!
//! From here rather than from a `#[cfg(test)]` module because claiming is `async`,
//! and an async path exercised only in-crate has its coverage counted from the copy
//! that never ran.
//!
//! The fake filesystem, `Remembering`, deliberately does **not** implement `claim`. The port's
//! default — a look followed by a write — is what a fake should use, and leaving it
//! in place is what proves the default works; the atomic override that matters is the
//! real adapter's, and that one is tested against a real filesystem beside it.
//!
//! Every case about a wait runs on a paused clock. The wait is five minutes of real
//! time and six hundred looks, and a suite that sat through either would be a suite
//! nobody runs — so the runtime advances its own timers the moment nothing is ready,
//! and the whole bound is exercised in the time it takes to read a map six hundred
//! times.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::{claimed, dispatch, released, Command, Ctx};
use lemonfiber_core::config::Settings;
use lemonfiber_core::error::codes::life::UNCLAIMABLE;
use lemonfiber_core::ports::filesystem::FileSystem;
use lemonfiber_core::ports::machine::Running;
use lemonfiber_core::ports::time::Clock;
use lemonfiber_core::ports::Narrator;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::machine::Living;
use lemonfiber_fixtures::ports::Stopped;
use lemonfiber_fixtures::remembering::Remembering;

/// Where a claim would go, given the settings below.
fn lockfile() -> PathBuf {
    PathBuf::from("/tmp/lemonfiber-lock-test/lifecycle.lock")
}

/// A context keeping its settings beside a scratch env file, on this filesystem.
fn ctx(files: &Arc<Remembering>) -> Ctx {
    lemonfiber_testing::a_context()
        .runner(Arc::new(lemonfiber_fixtures::ports::Idle))
        .filesystem(Arc::clone(files) as Arc<dyn FileSystem>)
        // Faked so a start's port pre-flight never reaches a real daemon: what else is
        // running on the machine a test happens to run on is not a fact the test is about.
        .images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .settings(Settings {
            env_file: Some(PathBuf::from("/tmp/lemonfiber-lock-test/.env")),
            ..Settings::default()
        })
        .build()
}

/// The same context, saying what it is waiting for where a case can read it.
fn ctx_narrating(files: &Arc<Remembering>, heard: &Arc<Heard>) -> Ctx {
    ctx(files).with_narrator(Arc::clone(heard) as Arc<dyn Narrator>)
}

/// A context that keeps no settings, and so has nowhere to put a claim.
fn ctx_without_settings(files: &Arc<Remembering>) -> Ctx {
    lemonfiber_testing::a_context()
        .runner(Arc::new(lemonfiber_fixtures::ports::Idle))
        .filesystem(Arc::clone(files) as Arc<dyn FileSystem>)
        // Faked so a start's port pre-flight never reaches a real daemon: what
        // else is running on the machine a test happens to run on is not a fact
        // the test is about.
        .images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .build()
}

/// A claim written by somebody else, as the file records one.
///
/// Assembled here rather than by claiming, because what is being driven is a run
/// arriving to find the stack already taken — and the pid has to be one this process
/// does not answer to for that to be what it is.
fn written(pid: u32, since: u64, doing: &str) -> String {
    format!("{pid}\n{since}\n{doing}")
}

/// A pid this process cannot have, so a claim carrying it is unambiguously somebody
/// else's.
///
/// Derived rather than written down: a literal would be this run's own pid on the
/// machine unlucky enough to be given it, and that machine would see the one
/// assertion here that is about telling the two apart fail for a reason nothing in
/// the file explains.
fn somebody_else() -> u32 {
    std::process::id().wrapping_add(1)
}

/// The moment the frozen clock in these contexts reads, twelve seconds before now.
const TWELVE_SECONDS_AGO: u64 = 1_790_812_788;

/// The whole point: the second operation happens, late, rather than not at all.
///
/// Two browser tabs half a second apart are the case this is for. Turning one of them
/// away makes the operator notice a refusal, work out that it was about timing rather
/// than about what they asked for, and ask again — where waiting makes it their turn
/// and then does what they asked.
#[tokio::test(start_paused = true)]
async fn the_second_operation_waits_for_its_turn_rather_than_being_turned_away() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let first = claimed(&ctx(&files), "up").await.ok();
    assert!(first.is_some(), "nothing held it, so the first run took it");

    // Both on this task rather than one of them spawned: the runtime advances its own
    // timers only when nothing is ready to run, and two futures joined here are idle
    // together at exactly the moments the wait depends on.
    let second_ctx = ctx_narrating(&files, &heard);
    let (second, ()) = tokio::join!(claimed(&second_ctx, "down"), async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if let Some(claim) = first {
            released(claim).await;
        }
    });

    assert!(
        second.is_ok(),
        "the second operation took the stack once the first gave it back: {:?}",
        second.err().map(|problem| problem.summary.clone())
    );
    let said = heard.said().join(" / ");
    assert!(
        said.contains("already working on this stack (up)"),
        "it was told what it was waiting for: {said}"
    );
    assert!(
        said.contains("taking the stack now"),
        "and told when the waiting ended: {said}"
    );
}

/// A claim records what the run holding it is doing, because that is what the next
/// run to arrive is shown.
#[tokio::test]
async fn a_claim_records_what_the_run_holding_it_is_doing() {
    let files = Arc::new(Remembering::default());

    let held = claimed(&ctx(&files), "up").await;
    assert!(held.is_ok());

    let marker = files.at(&lockfile()).unwrap_or_default();
    let lines: Vec<&str> = marker.lines().collect();
    assert_eq!(
        lines
            .first()
            .copied()
            .and_then(|pid| pid.parse::<u32>().ok()),
        Some(std::process::id()),
        "the process is still recorded, for whoever opens the file: {marker:?}"
    );
    assert_eq!(
        lines.last().copied(),
        Some("up"),
        "and so is the operation, for whoever has to wait behind it: {marker:?}"
    );
}

/// A wait that runs out is a refusal, because nothing here can tell a run that is
/// still going from one that was killed holding the stack.
#[tokio::test(start_paused = true)]
async fn a_run_whose_turn_never_comes_is_told_what_is_in_the_way() {
    let files = Arc::new(Remembering::default());
    files
        .write(
            &lockfile(),
            &written(somebody_else(), TWELVE_SECONDS_AGO, "up"),
        )
        .await;

    let refused = claimed(&ctx(&files), "down").await.err();
    let said = refused.map(|problem| {
        format!(
            "{} | {} | {}",
            problem.summary,
            problem.meaning,
            problem.detail.clone().unwrap_or_default()
        )
    });
    let said = said.unwrap_or_default();

    assert!(
        said.contains("another lemonfiber run is still working on this stack (up)"),
        "the operation in the way is named, and whose it is: {said}"
    );
    assert!(
        said.contains("12 seconds after that one started"),
        "twelve seconds between the stamp and this clock: {said}"
    );
    assert!(
        said.contains("waited 300 seconds for its turn"),
        "a refusal five minutes after the command says why it took five minutes: {said}"
    );
    assert!(
        said.contains(&format!("written by process {}", somebody_else())),
        "and the process is in the detail: {said}"
    );
    assert!(
        !said.contains("--force") && !said.contains("run this again"),
        "and no word of it is one surface's own: {said}"
    );
}

/// Being turned away by other work is not this product failing: it lies in the work
/// holding the stack, which is what a surface answering requests reads to say so.
#[tokio::test(start_paused = true)]
async fn a_refusal_for_other_work_lies_in_that_work() {
    let files = Arc::new(Remembering::default());
    files
        .write(
            &lockfile(),
            &written(somebody_else(), TWELVE_SECONDS_AGO, "up"),
        )
        .await;

    let refused = claimed(&ctx(&files), "down").await.err();

    assert_eq!(refused.map(|problem| problem.status()), Some(409));
}

/// The case a pid was always the wrong noun for.
///
/// Two browser tabs on one server share a process, so a message naming the pid that
/// holds the stack names the reader's own run back at them. What is in the way is
/// another client, and nothing about it is the operator's to kill.
#[tokio::test(start_paused = true)]
async fn a_refusal_about_this_server_does_not_hand_back_the_readers_own_process() {
    let files = Arc::new(Remembering::default());
    files
        .write(
            &lockfile(),
            &written(std::process::id(), TWELVE_SECONDS_AGO, "up"),
        )
        .await;

    let refused = claimed(&ctx(&files), "down").await.err();
    let said = refused.map(|problem| format!("{} | {}", problem.summary, problem.meaning));
    let said = said.unwrap_or_default();

    assert!(
        said.contains("another client of this server is still working on this stack (up)"),
        "the other tab is another client, not another lemonfiber: {said}"
    );
    assert!(
        !said.contains("pid"),
        "and the reader is not handed their own process id: {said}"
    );
}

/// A claim from a copy that recorded two lines still has to produce a sentence,
/// rather than a sentence with a hole where the operation should be.
#[tokio::test(start_paused = true)]
async fn a_claim_that_named_no_operation_still_reads_as_a_sentence() {
    let files = Arc::new(Remembering::default());
    files
        .write(
            &lockfile(),
            &format!("{}\n{TWELVE_SECONDS_AGO}", somebody_else()),
        )
        .await;

    let refused = claimed(&ctx(&files), "down").await.err();
    let said = refused.map(|problem| format!("{} | {}", problem.summary, problem.meaning));
    let said = said.unwrap_or_default();

    assert!(
        said.contains("is still working on this stack |"),
        "no operation is invented for one that was never recorded: {said}"
    );
    assert!(
        said.contains("12 seconds after that one started"),
        "the age it did record is still claimed: {said}"
    );
}

/// A claim written by something that did not finish writing it still has to produce
/// a sentence, rather than one with three holes in it.
#[tokio::test(start_paused = true)]
async fn a_claim_that_says_nothing_about_itself_still_reads_as_a_sentence() {
    let files = Arc::new(Remembering::default());
    files.write(&lockfile(), "").await;
    let heard = Arc::new(Heard::default());

    let refused = claimed(&ctx_narrating(&files, &heard), "down").await.err();
    let said = refused.map(|problem| {
        format!(
            "{} | {} | {}",
            problem.summary,
            problem.meaning,
            problem.detail.clone().unwrap_or_default()
        )
    });
    let said = said.unwrap_or_default();

    assert!(
        said.contains("another lemonfiber run is still working on this stack |"),
        "nothing is claimed about an operation that was never recorded: {said}"
    );
    assert!(
        !said.contains("after that one started"),
        "nor about when it started: {said}"
    );
    assert!(
        !said.contains("written by process"),
        "nor about which process wrote it: {said}"
    );
    assert!(
        heard
            .said()
            .join(" / ")
            .contains("another lemonfiber run is already working on this stack —"),
        "and the wait said as much while it waited: {}",
        heard.said().join(" / ")
    );
}

/// A switch stops some services and starts others, so it is a lifecycle operation
/// and the stack has to be claimed for it. Driven through `dispatch` rather than
/// through the switch directly, because what is being asserted is that the route a
/// surface takes claims — both surfaces reach a switch through this one.
#[tokio::test(start_paused = true)]
async fn a_switch_waits_for_the_stack_and_is_refused_when_the_wait_runs_out() {
    let files = Arc::new(Remembering::default());
    let held = claimed(&ctx(&files), "up").await;
    assert!(held.is_ok(), "nothing held it, so the first run took it");

    let refused = dispatch(
        Command::Switch {
            forms: vec!["library".to_owned()],
            offer: None,
        },
        &ctx(&files),
    )
    .await;

    let said = refused.err().map(|problem| problem.summary.clone());
    assert_eq!(
        said.as_deref()
            .map(|about| about.contains("working on this stack (up)")),
        Some(true),
        "the switch waited and then said what it waited for, rather than going on to \
         move services: {said:?}"
    );
}

/// Giving it back is what makes the next run possible; a lock that is only ever
/// taken is a stack nobody can operate twice.
#[tokio::test]
async fn giving_the_stack_back_lets_the_next_run_have_it() {
    let files = Arc::new(Remembering::default());
    let held = claimed(&ctx(&files), "up").await;

    assert!(held.is_ok());
    if let Ok(claim) = held {
        released(claim).await;
    }

    // Looked at before claiming again, because claiming again writes the marker
    // back and would hide whether releasing had removed it.
    assert!(
        files.at(&lockfile()).is_none(),
        "giving it back left nothing behind"
    );
    assert!(
        claimed(&ctx(&files), "down").await.is_ok(),
        "so the next run can have the stack"
    );
}

/// Whether `holds` comes true while the runtime is given a few turns to run what
/// is waiting.
async fn eventually(holds: impl Fn() -> bool) -> bool {
    for _ in 0..64 {
        if holds() {
            return true;
        }
        tokio::task::yield_now().await;
    }
    holds()
}

/// Work ended before it finishes gives the stack back all the same.
///
/// A browser releasing the job it was handed aborts the task at its next await, and
/// the line that releases the claim is never reached. A claim this server's own
/// process holds is never taken as abandoned, so a claim left behind would refuse
/// every later operation until the server restarted.
#[tokio::test]
async fn work_ended_before_it_finishes_gives_the_stack_back() {
    let files = Arc::new(Remembering::default());
    let holding = Arc::clone(&files);
    let work = tokio::spawn(async move {
        let _held = claimed(&ctx(&holding), "up").await;
        std::future::pending::<()>().await;
    });
    assert!(
        eventually(|| files.at(&lockfile()).is_some()).await,
        "the work took the stack"
    );

    work.abort();
    let _ended = work.await;
    assert!(
        eventually(|| files.at(&lockfile()).is_none()).await,
        "the claim was given back once the work ended"
    );

    let next = claimed(&ctx(&files), "down").await;
    assert!(next.is_ok(), "the next operation has the stack at once");
}

/// A run that was killed leaves the stack claimed for as long as the wait lasts, and
/// `--force` is how an operator who knows it is gone says so without sitting through
/// one.
#[tokio::test(start_paused = true)]
async fn forcing_takes_the_stack_without_waiting_for_a_run_that_is_gone() {
    let files = Arc::new(Remembering::default());
    files
        .write(&lockfile(), &written(somebody_else(), 1, "up"))
        .await;

    let forced = claimed(&ctx(&files).forcing(), "down").await;
    assert!(forced.is_ok(), "forcing takes it");
    assert!(
        claimed(&ctx(&files), "up").await.is_err(),
        "and having taken it, holds it"
    );
}

/// A rehearsal changes nothing, so it takes nothing away from a run that is changing
/// something — and being unable to rehearse during a real run would make the safe
/// command the awkward one.
#[tokio::test]
async fn a_rehearsal_claims_nothing_and_waits_for_nothing() {
    let files = Arc::new(Remembering::default());
    let marker = written(somebody_else(), 1, "up");
    files.write(&lockfile(), &marker).await;

    assert!(claimed(&ctx(&files).rehearsing(), "down").await.is_ok());
    assert_eq!(
        files.at(&lockfile()).as_deref(),
        Some(marker.as_str()),
        "and it did not disturb the claim that was there"
    );
}

/// A machine keeping no settings has nowhere to put a claim, which is a machine with
/// nothing to serialise rather than an error to report.
#[tokio::test]
async fn a_machine_that_keeps_no_settings_is_not_blocked_by_the_lock() {
    let files = Arc::new(Remembering::default());
    let held = claimed(&ctx_without_settings(&files), "up").await;

    assert!(held.is_ok());
    if let Ok(claim) = held {
        released(claim).await;
    }
    assert!(files.at(&lockfile()).is_none(), "nothing was written");
}

/// A context whose machine answers as `running` does, narrating to `heard`.
fn ctx_asking(files: &Arc<Remembering>, heard: &Arc<Heard>, running: &Arc<Living>) -> Ctx {
    ctx_narrating(files, heard).with_running(Arc::clone(running) as Arc<dyn Running>)
}

/// The case a handset found: a run killed holding the stack, days ago. Nothing is
/// waited on, because nothing is there to finish, and the run says what it took the
/// stack from.
#[tokio::test(start_paused = true)]
async fn a_claim_whose_run_has_gone_is_taken_at_once() {
    let files = Arc::new(Remembering::default());
    files
        .write(&lockfile(), &written(somebody_else(), 1_789_428_749, "up"))
        .await;
    let heard = Arc::new(Heard::default());
    let running = Living::saying(&[Some(false)]);

    let started = tokio::time::Instant::now();
    let taken = claimed(&ctx_asking(&files, &heard, &running), "down").await;

    assert!(taken.is_ok(), "the stack was taken");
    assert_eq!(started.elapsed(), Duration::ZERO, "without waiting at all");
    let marker = files.at(&lockfile()).unwrap_or_default();
    assert!(
        marker.ends_with("\ndown") && marker.starts_with(&std::process::id().to_string()),
        "and the claim is this run's now: {marker:?}"
    );
    let said = heard.said().join(" / ");
    assert_eq!(
        said,
        "the operation that held the stack (up), started 2026-09-14T23:32:29 UTC, is no \
         longer running — taking the stack"
    );
}

/// A holder the machine says is running is waited on exactly as before, and the
/// machine is asked every ten seconds rather than on every look.
#[tokio::test(start_paused = true)]
async fn a_claim_whose_run_is_still_there_is_waited_on() {
    let files = Arc::new(Remembering::default());
    files
        .write(
            &lockfile(),
            &written(somebody_else(), TWELVE_SECONDS_AGO, "up"),
        )
        .await;
    let heard = Arc::new(Heard::default());
    let running = Living::saying(&[Some(true)]);

    let refused = claimed(&ctx_asking(&files, &heard, &running), "down").await;

    assert!(refused.is_err(), "the wait ran out and was refused");
    assert_eq!(
        running.times(),
        31,
        "asked at the first look and every ten seconds"
    );
    assert!(
        !heard.said().join(" / ").contains("no longer running"),
        "and nothing was taken from it"
    );
}

/// A holder that dies while this run is waiting gives the stack up at the next time
/// the machine is asked, and the run says it was taken rather than that it finished.
#[tokio::test(start_paused = true)]
async fn a_run_that_dies_while_it_is_waited_on_gives_the_stack_up() {
    let files = Arc::new(Remembering::default());
    files
        .write(
            &lockfile(),
            &written(somebody_else(), TWELVE_SECONDS_AGO, "up"),
        )
        .await;
    let heard = Arc::new(Heard::default());
    let running = Living::saying(&[Some(true), Some(false)]);

    let started = tokio::time::Instant::now();
    let taken = claimed(&ctx_asking(&files, &heard, &running), "down").await;

    assert!(taken.is_ok());
    assert_eq!(
        started.elapsed(),
        Duration::from_secs(10),
        "at the next question"
    );
    let said = heard.said().join(" / ");
    assert!(
        said.contains("no longer running — taking the stack"),
        "{said}"
    );
    assert!(
        !said.contains("finished"),
        "it did not finish, it went: {said}"
    );
}

/// A machine that will not say is a holder waited on, and a claim this very process
/// wrote is never asked about at all: it is another client of this server.
#[tokio::test(start_paused = true)]
async fn a_holder_nobody_can_vouch_for_is_waited_on() {
    let files = Arc::new(Remembering::default());
    files
        .write(
            &lockfile(),
            &written(somebody_else(), TWELVE_SECONDS_AGO, "up"),
        )
        .await;
    let heard = Arc::new(Heard::default());
    let unanswered = Living::saying(&[None]);
    assert!(claimed(&ctx_asking(&files, &heard, &unanswered), "down")
        .await
        .is_err());

    files
        .write(
            &lockfile(),
            &written(std::process::id(), TWELVE_SECONDS_AGO, "up"),
        )
        .await;
    let everything_gone = Living::saying(&[Some(false)]);
    assert!(
        claimed(&ctx_asking(&files, &heard, &everything_gone), "down")
            .await
            .is_err()
    );
    assert_eq!(
        everything_gone.times(),
        0,
        "this process is not asked about"
    );
}

/// Another run that found the same holder gone and took the stack first has a claim
/// of its own, and that one is not removed on the strength of the old holder's death.
#[tokio::test(start_paused = true)]
async fn a_claim_that_changed_while_the_machine_was_asked_is_left_alone() {
    let files = Arc::new(Remembering::default());
    files
        .write(&lockfile(), &written(somebody_else(), 1, "up"))
        .await;
    let heard = Arc::new(Heard::default());
    let theirs = written(
        somebody_else().wrapping_add(1),
        TWELVE_SECONDS_AGO,
        "restart",
    );
    let running = {
        let files = Arc::clone(&files);
        let theirs = theirs.clone();
        Living::meanwhile(&[Some(false), Some(true)], move || {
            files.put(&lockfile(), &theirs);
        })
    };

    let refused = claimed(&ctx_asking(&files, &heard, &running), "down").await;

    assert!(refused.is_err(), "the new holder was waited on");
    assert_eq!(
        files.at(&lockfile()),
        Some(theirs),
        "and its claim was left in place"
    );
}

/// A claim that names its run by something else than a number names no process to ask about,
/// so nobody says that run has gone and its claim is not taken.
#[tokio::test(start_paused = true)]
async fn a_claim_whose_holder_is_no_number_is_waited_on_and_never_taken() {
    let files = Arc::new(Remembering::default());
    let theirs = "somebody\n1\nup";
    files.put(&lockfile(), theirs);
    let heard = Arc::new(Heard::default());
    let everything_gone = Living::saying(&[Some(false)]);

    let refused = claimed(&ctx_asking(&files, &heard, &everything_gone), "down").await;

    assert!(refused.is_err(), "the wait ran out and was refused");
    assert_eq!(everything_gone.times(), 0, "no process was asked about");
    assert_eq!(files.at(&lockfile()).as_deref(), Some(theirs));
}

/// A claim given back between two looks is not one a run left behind: the next look takes
/// the stack as from a run that finished, and no process is asked about.
#[tokio::test(start_paused = true)]
async fn a_claim_given_back_before_it_is_read_is_not_taken_over() {
    let files = Arc::new(Remembering::default());
    files.put(&lockfile(), &written(somebody_else(), 1, "up"));
    files.leave(&lockfile());
    let heard = Arc::new(Heard::default());
    let everything_gone = Living::saying(&[Some(false)]);
    let started = tokio::time::Instant::now();

    let taken = claimed(&ctx_asking(&files, &heard, &everything_gone), "down").await;

    assert!(taken.is_ok(), "the stack was free at the next look");
    assert_eq!(started.elapsed(), Duration::from_millis(500));
    assert_eq!(everything_gone.times(), 0, "no process was asked about");
    let said = heard.said().join(" / ");
    assert!(said.contains("the other operation finished"), "{said}");
    assert!(!said.contains("no longer running"), "{said}");
}

/// An uninstall takes the settings away while another run waits for its turn. That run
/// was asked for on a machine that had them, so it does not go on as on one that never
/// did, and it puts nothing back where the configuration was.
#[tokio::test(start_paused = true)]
async fn a_run_whose_configuration_went_while_it_waited_says_so_and_does_nothing() {
    let files = Arc::new(Remembering::default());
    let settings = lockfile().with_file_name(".env");
    files.write(&settings, "PUID=1000").await;
    let removal = claimed(&ctx(&files), "uninstall").await.ok();
    assert!(removal.is_some());

    let waiting = ctx(&files);
    let (refused, ()) = tokio::join!(claimed(&waiting, "up"), async {
        tokio::time::sleep(Duration::from_secs(20)).await;
        files.remove(&settings).await;
        if let Some(removal) = removal {
            released(removal).await;
        }
    });

    let refused = refused.err();
    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.summary.contains("was removed while this waited")),
        "{refused:?}"
    );
    assert_eq!(files.at(&lockfile()), None, "and it claims nothing");
}

/// A directory the claim cannot be written to is no other run's doing, so nobody is told
/// to wait for one: the refusal comes at once, with the directory and what the machine said.
#[tokio::test(start_paused = true)]
async fn a_claim_that_cannot_be_written_is_refused_at_once_naming_the_directory() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("unwritable-claim");
    let directory = scratch.path().join("settings");
    assert!(std::fs::write(&directory, "a file where a directory belongs").is_ok());
    let heard = Arc::new(Heard::default());
    let ctx = lemonfiber_testing::a_context()
        .settings(Settings {
            env_file: Some(directory.join(".env")),
            ..Settings::default()
        })
        .build()
        .with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>);
    let began = tokio::time::Instant::now();

    let refused = claimed(&ctx, "up").await.err();

    assert!(began.elapsed() < Duration::from_secs(2));
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMABLE)
    );
    assert!(
        refused.is_some_and(|problem| problem.summary.contains(&directory.display().to_string()))
    );
    assert!(heard.said().is_empty(), "a wait was announced");
}

/// The claim of a run that has gone, or one taken by force, that will not go away: said at
/// once rather than looked at for ever.
#[tokio::test(start_paused = true)]
async fn a_claim_that_cannot_be_taken_away_is_refused_and_stands() {
    for force in [false, true] {
        let files = Arc::new(Remembering::default());
        let left = written(somebody_else(), TWELVE_SECONDS_AGO, "up");
        files.put(&lockfile(), &left);
        files.fix();
        let heard = Arc::new(Heard::default());
        let mut ctx = ctx_asking(&files, &heard, &Living::saying(&[Some(false)]));
        ctx.force = force;

        let refused = claimed(&ctx, "down").await.err();

        assert_eq!(refused.map(|problem| problem.code), Some(UNCLAIMABLE));
        assert_eq!(files.at(&lockfile()), Some(left));
    }
}

/// A claim that lost a part of what was written in it is still the one this run made, so
/// giving the stack back takes it away.
#[tokio::test(start_paused = true)]
async fn a_claim_cut_short_is_given_back_and_does_not_hold_the_stack() {
    for kept in [0, 3] {
        let files = Arc::new(Remembering::default());
        let Ok(claim) = claimed(&ctx(&files), "up").await else {
            unreachable!("nothing holds the stack")
        };
        let whole = files.at(&lockfile()).unwrap_or_default();
        files.put(&lockfile(), whole.get(..kept).unwrap_or_default());

        released(claim).await;

        assert_eq!(files.at(&lockfile()), None, "{kept}");
    }
}

/// A claim with nothing in it names no process to ask about. One that has stood for longer
/// than a run waits is taken, and one just made is waited on: its run may still be writing it.
#[tokio::test(start_paused = true)]
async fn a_claim_that_names_nobody_is_taken_once_it_has_stood_for_minutes() {
    let now = Stopped::today().now();
    let minutes = |many: u64| now.checked_sub(Duration::from_secs(many * 60));
    for (made, freed) in [(minutes(6), true), (minutes(1), false), (None, false)] {
        let files = Arc::new(Remembering::default());
        files.put(&lockfile(), "");
        if let Some(made) = made {
            files.dated(made);
        }
        let heard = Arc::new(Heard::default());

        let taken = claimed(&ctx_narrating(&files, &heard), "down").await;

        assert_eq!(taken.is_ok(), freed, "{made:?}");
        let said = heard.said().join(" / ");
        assert_eq!(said.contains("names no run"), freed, "{said}");
    }
}

/// What a stopped operation left running holds the stack only while it runs, whatever the run
/// that wrote the claim has come to.
#[tokio::test(start_paused = true)]
async fn a_claim_that_names_only_what_has_ended_is_taken_at_once() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let left = format!("{}\nleft 41 7 docker-compose", written(1, 2, "up"));
    files.put(&lockfile(), &left);

    let held = claimed(&ctx_narrating(&files, &heard), "down").await;

    assert!(held.is_ok());
    assert_eq!(
        heard.said(),
        ["everything an operation that was stopped had started has ended — taking the stack"]
    );
    let claim = files.at(&lockfile()).unwrap_or_default();
    assert!(claim.ends_with("down"), "{claim}");
}
