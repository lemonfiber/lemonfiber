//! What the engine brought back before the data drive was there.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::ports::filesystem::Presence;
use crate::ports::hosting::{Held, Manager, Standing};
use lemonfiber_fixtures::hosting::Hosting;
use lemonfiber_fixtures::mounted::{Drive, Mounts};
use lemonfiber_fixtures::support::Recording;

/// What each service here holds of the data location: a folder beneath it.
const BENEATH: (&str, &str) = ("/data/media", "/media");

/// A machine asked to bring the library back, running `services` over a data drive that
/// answers with `looks` in turn and then the last for good, and what its `docker` was told.
fn machine(
    name: &str,
    services: &[&str],
    looks: Vec<Presence>,
    answer: Output,
) -> (Ctx, Arc<Recording>) {
    let engine =
        Reporting::holding(services, Lifecycle::Running, Health::Healthy).mounting(&[BENEATH]);
    let mut ctx = ctx_at(name, plugged_in(1_000), Arc::new(engine));
    ctx.settings.data_root = Some("/data".into());
    let runner = Arc::new(Recording::answering(Ok(answer)));
    ctx.seams.runner = runner.clone();
    asked_for_the_library(&ctx);
    let drive = Drive::settling(looks);
    (ctx.with_volume(Arc::new(drive)), runner)
}

/// Each call that has `docker` do `what` to a container by itself.
fn told(runner: &Recording, what: &str) -> Vec<String> {
    let alone = format!("docker {what} ");
    let calls = runner.seen().into_iter().map(|argv| argv.join(" "));
    calls.filter(|argv| argv.starts_with(&alone)).collect()
}

#[tokio::test(start_paused = true)]
async fn a_drive_still_away_stops_what_came_back_and_starts_nothing() {
    let services = ["jellyfin", "sonarr"];
    let (ctx, runner) = machine("boot-away", &services, vec![Presence::Gone], spoke(""));

    let refused = run(&ctx).await.err();

    let stops = told(&runner, "stop");
    assert!(!stops.is_empty() && stops.iter().all(|one| one == "docker stop id-jellyfin"));
    assert!(!runner.ran("up"), "nothing is started over it");
    let summary = refused.as_ref().map(|one| one.summary.clone());
    assert!(
        summary.as_ref().is_some_and(|said| {
            said.contains("The data drive is missing")
                && said.contains("Stopped: jellyfin")
                && said.contains("sonarr still runs over it; docker stop id-sonarr stops it")
        }),
        "{summary:?}"
    );
    assert!(refused
        .and_then(|one| one.remedies.first().cloned())
        .is_some_and(|remedy| remedy.detail.as_deref() == Some("lemonfiber up library")));
    assert_eq!(
        standing(&ctx),
        summary,
        "and it is said at the next command"
    );
    let (ctx, heard) = listening(ctx);
    reported(&ctx).await;
    let said = heard.said().join("\n");
    assert!(said.contains("(lemonfiber up library)"), "{said}");
}

#[tokio::test(start_paused = true)]
async fn one_that_cannot_be_stopped_is_named_with_why() {
    let stuck = refused("it is stuck");
    let (ctx, _) = machine("boot-stuck", &["jellyfin"], vec![Presence::Gone], stuck);
    let said = run(&ctx).await.err().map(|one| one.summary);
    assert!(
        said.as_ref().is_some_and(|said| said
            .contains("jellyfin could not be stopped: it is stuck")
            && !said.contains("Stopped:")),
        "{said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_drive_that_turns_up_has_what_came_back_before_it_restarted() {
    let looks = vec![Presence::Gone, Presence::On(9)];
    let (ctx, runner) = machine("boot-late", &["jellyfin"], looks, spoke(""));
    let (ctx, heard) = listening(ctx);

    let _ = run(&ctx).await;

    assert_eq!(told(&runner, "restart"), ["docker restart id-jellyfin"]);
    assert!(told(&runner, "stop").is_empty());
    assert!(heard
        .said()
        .join("\n")
        .contains("so they were restarted: jellyfin"));
    assert!(runner.ran("up"), "and the start goes on");
}

#[tokio::test(start_paused = true)]
async fn a_drive_that_is_there_or_does_not_say_leaves_what_came_back_alone() {
    for (name, looks) in [
        ("boot-there", vec![Presence::On(9)]),
        ("boot-unsaid", vec![Presence::Unknown]),
        (
            "boot-turned-unsaid",
            vec![Presence::Gone, Presence::Unknown],
        ),
        (
            "boot-unsaid-at-the-stop",
            vec![
                Presence::Gone,
                Presence::Gone,
                Presence::Gone,
                Presence::Unknown,
            ],
        ),
    ] {
        let (ctx, runner) = machine(name, &["jellyfin"], looks, spoke(""));
        let _ = run(&ctx).await;
        assert!(told(&runner, "stop").is_empty(), "{name}");
        assert!(told(&runner, "restart").is_empty(), "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_drive_away_with_no_engine_to_ask_stops_nothing() {
    let (mut ctx, runner) = machine("boot-engineless", &[], vec![Presence::Gone], spoke(""));
    ctx.seams.engine = never_there();
    let ran = run(&ctx).await;
    assert_eq!(held(&ran).as_deref(), Some(super::super::ENGINE_NEVER_CAME));
    assert!(ran.is_ok_and(|report| !report.declined()), "it failed");
    assert!(told(&runner, "stop").is_empty());
    let filed = crate::app::conditions::load(&ctx).get(CHECK).cloned();
    assert!(
        filed.as_ref().is_some_and(|one| {
            one.summary.contains("The data drive is missing")
                && one.remedies.first().and_then(|one| one.detail.as_deref())
                    == Some("lemonfiber down")
                && one.remedies.get(1).and_then(|one| one.detail.as_deref())
                    == Some("lemonfiber up library")
        }),
        "{filed:?}"
    );
}

/// An engine that answers only at the second wait still has what it brought back stopped.
#[tokio::test(start_paused = true)]
async fn an_engine_that_answers_late_has_what_it_brought_back_stopped() {
    let (mut ctx, runner) = machine("boot-late-engine", &[], vec![Presence::Gone], spoke(""));
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy)
            .mounting(&[("/data", "/data")])
            .waking_after(4),
    );

    let refused = run(&ctx).await.err();

    assert!(refused.is_some_and(|one| one.summary.contains("Stopped: jellyfin")));
    assert!(!told(&runner, "stop").is_empty() && !runner.ran("up"));
}

/// A drive that does not answer the first look is looked for again: stopped over where it is
/// then away, and left alone where it only answered late. On a machine that starts nothing at
/// boot, where no start asked for after it looks for the drive again.
#[tokio::test(start_paused = true)]
async fn a_drive_silent_at_first_is_looked_for_again() {
    for (name, looks, stopped) in [
        ("boot-silent-away", vec![Presence::Gone], true),
        ("boot-silent-there", vec![Presence::On(9)], false),
    ] {
        let (ctx, runner) = machine(name, &["jellyfin"], Vec::new(), spoke(""));
        let mut returning = Returning::default().answering(false);
        returning.started(&["library".to_owned()]);
        asked(&ctx, &returning);
        let slow = Drive::settling(looks).starting(Duration::from_secs(60));
        let _ = run(&ctx.with_volume(Arc::new(slow))).await;
        assert_eq!(!told(&runner, "stop").is_empty(), stopped, "{name}");
        assert!(told(&runner, "restart").is_empty(), "{name}");
    }
}

/// A drive that is back right before the stop has what ran over it restarted, and the start
/// goes on.
#[tokio::test(start_paused = true)]
async fn a_drive_back_before_the_stop_has_what_came_back_restarted() {
    let gone = Presence::Gone;
    let looks = vec![gone, gone, gone, Presence::On(9)];
    let (ctx, runner) = machine("boot-back", &["jellyfin"], looks, spoke(""));

    let _ = run(&ctx).await;

    assert!(told(&runner, "stop").is_empty());
    assert_eq!(told(&runner, "restart"), ["docker restart id-jellyfin"]);
    assert!(runner.ran("up"));
}

/// What the guard stopped at this restart is started by nobody but somebody: not by the start
/// at boot once the drive is back, and by an operator who asks.
#[tokio::test(start_paused = true)]
async fn what_the_guard_stopped_is_not_started_again_by_the_boot() {
    let (ctx, runner) = machine("boot-guarded", &[], vec![Presence::On(9)], spoke(""));
    super::super::guard_stops(&ctx).await;

    let refused = run(&ctx).await.err();

    assert!(
        refused.as_ref().is_some_and(|one| {
            one.summary
                .contains("the guard stopped what ran over /data")
                && one.remedies.first().and_then(|one| one.detail.as_deref())
                    == Some("lemonfiber up library")
        }),
        "{refused:?}"
    );
    assert!(!runner.ran("up"), "nothing is started");

    let rehearsed = ctx.clone().rehearsing();
    assert!(super::super::left_stopped(&rehearsed).await.is_ok());
    let by_itself = ctx.clone().by_itself();
    assert!(super::super::left_stopped(&by_itself).await.is_err());
    assert!(super::super::left_stopped(&ctx).await.is_ok());
    assert!(
        super::super::left_stopped(&by_itself).await.is_ok(),
        "somebody started it since"
    );
}

/// What it stopped before the last restart, or on a machine that does not say when it started,
/// holds nothing back.
#[tokio::test]
async fn what_the_guard_stopped_before_this_restart_holds_nothing_back() {
    let (ctx, _) = machine("boot-guarded-before", &[], vec![Presence::On(9)], spoke(""));
    super::super::guard_stops(&ctx).await;
    let later = ctx.with_started(Arc::new(plugged_in(2_000))).by_itself();
    assert!(super::super::left_stopped(&later).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_boot_stops_nothing_over_a_drive_that_is_away() {
    let (ctx, runner) = machine(
        "boot-rehearsed",
        &["jellyfin"],
        vec![Presence::Gone],
        spoke(""),
    );
    let _ = run(&ctx.rehearsing()).await;
    assert!(told(&runner, "stop").is_empty());
}

/// A machine whose drive goes, leaving its folder, once a start runs, and is back once `back`
/// stops ran; what its `docker` was told.
fn going(name: &str, back: Option<usize>) -> (Ctx, Arc<Recording>) {
    let engine = Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy)
        .mounting(&[("/Volumes/Media", "/data")]);
    let mut ctx = ctx_at(name, plugged_in(1_000), Arc::new(engine));
    ctx.settings.data_root = Some("/Volumes/Media".into());
    let beside = ctx.settings.env_file.as_ref();
    ctx.settings.stack_dir = beside.map(|env| env.with_file_name("stack"));
    let mounts = Arc::new(Mounts::default()).mounted("/Volumes/Media", Presence::On(9));
    let (goes, returns) = (Arc::clone(&mounts), Arc::clone(&mounts));
    let (went, stops) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let runner = Recording::answering(Ok(spoke("")))
        .on("up", move || {
            if went.fetch_add(1, Ordering::SeqCst) == 0 {
                goes.unmounted("/Volumes/Media");
            }
        })
        .on("stop", move || {
            if Some(stops.fetch_add(1, Ordering::SeqCst) + 1) == back {
                let _ = returns.mounted("/Volumes/Media", Presence::On(9));
            }
        });
    let runner = Arc::new(runner);
    ctx.seams.runner = runner.clone();
    asked_for_the_library(&ctx);
    (ctx.with_volume(mounts), runner)
}

/// How many times the stack was started.
fn starts(runner: &Recording) -> usize {
    let up = |argv: &&Vec<String>| argv.iter().any(|word| word == "up");
    runner.seen().iter().filter(up).count()
}

/// A drive that goes while the start at boot runs and stays away has what was started stopped,
/// is what the boot is said to have failed of, and starts nothing over the folder it left.
#[tokio::test(start_paused = true)]
async fn a_drive_that_goes_while_the_boot_starts_the_stack_has_it_stopped() {
    let (ctx, runner) = going("boot-went", None);

    let refused = run(&ctx).await.err();

    assert_eq!(starts(&runner), 1, "no later try starts over the folder");
    let stops = told(&runner, "stop");
    assert!(!stops.is_empty() && stops.iter().all(|one| one == "docker stop id-jellyfin"));
    assert!(refused.is_some());
    let filed = crate::app::conditions::load(&ctx).get(CHECK).cloned();
    assert!(
        filed.is_some_and(|one| !one.meaning.contains("nothing has been running")
            && one.remedies.first().and_then(|one| one.detail.as_deref())
                == Some("lemonfiber up library"))
    );
}

/// One that is back before the next try has the stack started once more, and not before what
/// ran over the folder was stopped.
#[tokio::test(start_paused = true)]
async fn a_drive_that_is_back_at_the_next_try_has_the_stack_started_again() {
    let (ctx, runner) = going("boot-went-and-back", Some(2));

    let _ = run(&ctx).await;

    assert_eq!(starts(&runner), 2);
    assert!(!told(&runner, "stop").is_empty());
}

/// A start tried again makes the containers over the drive anew where that is there, and leaves
/// them where it is not or on a rehearsal.
#[tokio::test(start_paused = true)]
async fn containers_are_made_anew_only_over_a_drive_that_is_there() {
    let forms = ["library".to_owned()];
    for (name, found, rehearsed, anew) in [
        ("boot-anew", Presence::On(9), false, true),
        ("boot-anew-away", Presence::Gone, false, false),
        ("boot-anew-rehearsed", Presence::On(9), true, false),
    ] {
        let (mut ctx, runner) = machine(name, &[], vec![found], spoke(""));
        ctx.seams.engine = Arc::new(
            Reporting::holding(&["jellyfin"], Lifecycle::Exited, Health::None).mounting(&[BENEATH]),
        );
        if rehearsed {
            ctx = ctx.rehearsing();
        }
        super::super::drive::made_anew(&ctx, &forms).await;
        let taken = told(&runner, "rm") == ["docker rm id-jellyfin"];
        assert_eq!(taken, anew, "{name}");
    }
}

/// A machine whose guard stands as `standing` in its service manager, and what was said.
fn hosting_a_guard(
    name: &str,
    manager: &Arc<Hosting>,
    standing: Option<Held>,
) -> (Ctx, Arc<Heard>) {
    let (mut ctx, _) = machine(name, &[], vec![Presence::On(9)], spoke(""));
    ctx.settings.program = Some("/usr/local/bin/lemonfiber".into());
    ctx.settings.hosted = Some("/records".into());
    if let Some(held) = standing {
        manager.hold("watch", held);
    }
    listening(ctx.with_hosting(manager.clone()))
}

/// The guard ends by itself, and its manager then says it does not run.
async fn ends_by_itself(ctx: &Ctx, manager: &Hosting) {
    super::super::guard_stops(ctx).await;
    super::super::guard_ended(ctx).await;
    manager.hold("watch", Hosting::installed("watch", Standing::Stopped));
}

/// An installed guard that ended by itself is started again by the next start somebody asks for,
/// which says so, and by that one alone; not by the start at boot, nor on a rehearsal.
#[tokio::test(start_paused = true)]
async fn a_guard_that_ended_by_itself_is_started_again_by_the_next_start_asked_for() {
    for kind in [Manager::Systemd, Manager::Launchd, Manager::TaskScheduler] {
        let manager = Hosting::with(kind);
        let running = Hosting::installed("watch", Standing::Running);
        let (ctx, heard) = hosting_a_guard("boot-guard-again", &manager, Some(running));
        ends_by_itself(&ctx, &manager).await;

        let _ = super::super::left_stopped(&ctx.clone().by_itself()).await;
        assert!(super::super::left_stopped(&ctx.clone().rehearsing())
            .await
            .is_ok());
        assert!(manager.placed().is_empty(), "nobody asked for a start yet");

        for _ in 0..2 {
            assert!(super::super::left_stopped(&ctx).await.is_ok());
        }

        let placed = manager.placed();
        assert!(
            matches!(placed.as_slice(), [one] if one.name == "watch"),
            "{placed:?}"
        );
        let said = heard.said();
        assert!(
            matches!(said.as_slice(), [one] if one.ends_with("and was started again")),
            "{said:?}"
        );
    }
}

/// One the operator stopped or took off, one installed anew since, one another installation put
/// there, and one that was never installed stay as they are, and nothing is said.
#[tokio::test(start_paused = true)]
async fn a_guard_that_did_not_end_by_itself_stays_as_it_was_left() {
    let stopped = || Hosting::installed("watch", Standing::Stopped);
    let running = || Hosting::installed("watch", Standing::Running);
    let theirs = Held {
        output: Some("/elsewhere/watch.log".into()),
        ..stopped()
    };

    let manager = Hosting::with(Manager::Systemd);
    let (ctx, heard) = hosting_a_guard("boot-guard-stopped", &manager, Some(stopped()));
    super::super::guard_stops(&ctx).await;
    super::super::guard_ended(&ctx).await;
    assert!(
        super::super::left_stopped(&ctx).await.is_ok(),
        "a watch at a terminal ended"
    );

    manager.hold("watch", running());
    ends_by_itself(&ctx, &manager).await;
    super::super::guard_settled(&ctx);
    assert!(
        super::super::left_stopped(&ctx).await.is_ok(),
        "another began, and was stopped"
    );

    manager.hold("watch", running());
    ends_by_itself(&ctx, &manager).await;
    manager.hold("watch", theirs);
    assert!(super::super::left_stopped(&ctx).await.is_ok(), "not ours");

    manager.hold("watch", running());
    ends_by_itself(&ctx, &manager).await;
    manager.hold("watch", Held::absent());
    assert!(super::super::left_stopped(&ctx).await.is_ok(), "taken off");

    assert!(manager.placed().is_empty(), "{:?}", manager.placed());
    assert!(heard.said().is_empty(), "{:?}", heard.said());
}

/// Installing the guard, and taking it off, settles that it ended by itself.
#[tokio::test(start_paused = true)]
async fn a_guard_installed_or_taken_off_since_is_not_started_again() {
    use crate::app::command::{Hostable, Keeping};

    let what = Hostable::Watch;
    let forms = Vec::new();
    for asked in [Keeping::Install { what, forms }, Keeping::Remove { what }] {
        let manager = Hosting::with(Manager::Systemd);
        let running = Hosting::installed("watch", Standing::Running);
        let (ctx, heard) = hosting_a_guard("boot-guard-settled", &manager, Some(running));
        ends_by_itself(&ctx, &manager).await;
        assert!(crate::app::hosting::hosting(&ctx, asked).await.is_ok());
        let placed = manager.placed().len();
        manager.hold("watch", Hosting::installed("watch", Standing::Stopped));

        assert!(super::super::left_stopped(&ctx).await.is_ok());

        assert_eq!(manager.placed().len(), placed);
        assert!(heard.said().is_empty(), "{:?}", heard.said());
    }
}

/// One that cannot be started again is said with why, and with the command that starts it.
#[tokio::test(start_paused = true)]
async fn a_guard_that_cannot_be_started_again_is_said_with_the_command() {
    let manager = Hosting::with(Manager::Systemd);
    let running = Hosting::installed("watch", Standing::Running);
    let (ctx, heard) = hosting_a_guard("boot-guard-refused", &manager, Some(running));
    let stopped = || Hosting::installed("watch", Standing::Stopped);
    for (refused, why) in [(true, "it is masked"), (false, "it did not start")] {
        ends_by_itself(&ctx, &manager).await;
        if refused {
            manager.refuse_next(why, stopped());
        } else {
            manager.start_nothing();
        }

        assert!(
            super::super::left_stopped(&ctx).await.is_ok(),
            "the start goes on"
        );

        let said = heard.said().pop().unwrap_or_default();
        assert!(
            said.contains("could not be started again")
                && said.contains(why)
                && said.ends_with("this starts it: lemonfiber hosting install watch"),
            "{said}"
        );
    }
}
