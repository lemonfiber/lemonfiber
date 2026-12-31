use std::iter::once;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::{installed, starts_again, Ended, Over};
use crate::app::engine::grounded::LOOKS;
use crate::app::watch::{recording, supervise};
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::Problem;
use crate::journal::Kind;
use crate::model::SupervisionReport;
use crate::ports::docker::{ExecOutput, Health, Lifecycle};
use crate::ports::filesystem::Presence;
use crate::ports::hosting::{Manager, Standing};
use crate::ports::process::Output;
use crate::ports::Narrator;
use crate::test_support::{a_context, refused, spoke, Holds as _, Reporting};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::hosting::Hosting;
use lemonfiber_fixtures::mounted::{Drive, Mounts};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Recording;

/// Where every container here has the data location, and its own settings.
const MOUNTS: [(&str, &str); 2] = [("/data/media", "/data"), ("/srv/config", "/config")];

/// A machine and what it was told and said.
struct Machine {
    ctx: Ctx,
    runner: Arc<Recording>,
    heard: Arc<Heard>,
}

/// A machine whose data lives at `/data`, running `services` over it, whose `docker` answers
/// `answer` and whose containers say of their volumes what `inside` holds.
fn machine(named: &str, services: &[&str], answer: Output, inside: Option<&str>) -> Machine {
    let dir = Scratch::new(named);
    assert!(std::fs::write(dir.join(".env"), "").is_ok());
    let runner = Arc::new(Recording::answering(Ok(answer)));
    let heard = Arc::new(Heard::default());
    let mut engine =
        Reporting::holding(services, Lifecycle::Running, Health::Healthy).mounting(&MOUNTS);
    if let Some(inside) = inside {
        engine = engine.answering_exec(ExecOutput {
            status: Some(0),
            stdout: inside.to_owned(),
        });
    }
    let ctx = a_context()
        .runner(runner.clone())
        .engine(Arc::new(engine))
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            data_root: Some("/data".into()),
            ..Settings::default()
        })
        .build()
        .with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>)
        .with_volume(Arc::new(Drive::settling(vec![Presence::On(9)]).beside(
            Path::new("/srv/config"),
            Drive::settling(vec![Presence::On(4)]),
        )))
        .holding(dir);
    Machine { ctx, runner, heard }
}

/// Guard the library over `drive`.
async fn guarding(ctx: &Ctx, drive: &Drive) -> Result<SupervisionReport, Box<Problem>> {
    let forms = ["library".to_owned()];
    supervise(ctx, drive, &forms, Duration::from_secs(5)).await
}

/// Each `docker` call `runner` was handed, without the ones that name the project.
fn told(runner: &Recording) -> Vec<String> {
    runner
        .seen()
        .into_iter()
        .map(|argv| argv.join(" "))
        .filter(|argv| argv.starts_with("docker ") && !argv.contains("compose"))
        .collect()
}

/// What the journal beside `ctx`'s settings holds.
fn journalled(ctx: &Ctx) -> Vec<Kind> {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let at = env.with_file_name(crate::config::paths::JOURNAL);
    crate::app::recover::journal_at(&at)
        .map(|journal| {
            journal
                .changes()
                .iter()
                .map(|one| one.kind.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// A guard that begins over a drive that stays away stops what the engine had started over it,
/// names it with the command that starts it again, and leaves what is not its own running.
#[tokio::test(start_paused = true)]
async fn a_drive_that_stays_away_stops_what_was_started_over_it() {
    let machine = machine("over-away", &["jellyfin", "sonarr"], spoke(""), None);
    let began = tokio::time::Instant::now();

    let report = guarding(&machine.ctx, &Drive::playing(Vec::new())).await;

    assert!(
        began.elapsed() >= Duration::from_secs(120),
        "it looked again"
    );
    let report = report.ok();
    assert!(report
        .as_ref()
        .is_some_and(|one| one.reason.contains("the data drive is missing")
            && one.stopped
            && one.services == ["jellyfin"]
            && one.starts_again.as_deref() == Some("lemonfiber up library")));
    let outside = report.map(|one| one.outside).unwrap_or_default();
    assert!(
        matches!(outside.as_slice(), [one] if one.service == "sonarr"
            && one.command == ["docker", "stop", "id-sonarr"])
    );
    let told = told(&machine.runner);
    assert!(!told.is_empty() && told.iter().all(|one| one == "docker stop id-jellyfin"));
    assert_eq!(
        journalled(&machine.ctx),
        [Kind::Ran {
            service: "jellyfin".to_owned(),
            running: false,
        }]
    );
}

/// Where nothing runs over it, a guard that begins over a drive that stays away goes on waiting
/// for it, and guards it once it is there.
#[tokio::test(start_paused = true)]
async fn a_drive_that_stays_away_with_nothing_over_it_is_waited_for() {
    let machine = machine("over-nothing", &[], spoke(""), None);
    let mut looks = vec![Presence::Gone; 500];
    looks.push(Presence::On(9));
    let drive = Drive::playing(looks);

    let waiting = guarding(&machine.ctx, &drive);
    let ended = tokio::time::timeout(Duration::from_secs(7_200), waiting).await;

    assert!(ended.is_err(), "it goes on");
    assert!(drive.looked() > 500, "it looked on");
    let said = machine.heard.said();
    assert!(
        said.last()
            .is_some_and(|one| one.starts_with("nothing runs over it")),
        "it guarded the drive, and that went again: {said:?}"
    );
}

/// A drive that turns up behind what the engine started has each of the guard's own services
/// restarted, and said with why, and the guard then keeps watch.
#[tokio::test(start_paused = true)]
async fn a_drive_that_turns_up_late_restarts_what_was_started_before_it() {
    let machine = machine("over-late", &["jellyfin", "sonarr"], spoke(""), None);
    let drive = Drive::playing(vec![Presence::Gone, Presence::Gone, Presence::On(9)]);

    let report = guarding(&machine.ctx, &drive).await;

    assert!(report.is_ok_and(|one| one.reason.contains("no longer present")));
    let told = told(&machine.runner);
    assert_eq!(
        told.first().map(String::as_str),
        Some("docker restart id-jellyfin")
    );
    assert!(!told.iter().any(|one| one.contains("restart id-sonarr")));
    let said = machine.heard.said().join("\n");
    assert!(
        said.contains("so they were restarted: jellyfin") && said.contains("keeps writing"),
        "{said}"
    );
    assert!(journalled(&machine.ctx).contains(&Kind::Restarted {
        service: "jellyfin".to_owned(),
    }));
}

/// A service that cannot be restarted is said, with why and what it goes on doing.
#[tokio::test(start_paused = true)]
async fn a_service_that_will_not_restart_is_said_with_why() {
    let machine = machine("over-stuck", &["jellyfin"], refused("it is stuck"), None);
    let root = Path::new("/data");
    let mine = Some(vec!["jellyfin".to_owned()]);

    Over::services(&machine.ctx, root, mine, recording::WATCH)
        .restart()
        .await;

    let said = machine.heard.said().join("\n");
    assert!(
        said.contains("jellyfin started before the data drive was there")
            && said.contains("it is stuck"),
        "{said}"
    );
    assert!(!said.contains("were restarted"), "{said}");
    assert!(journalled(&machine.ctx).is_empty());
}

/// A drive that was there at the first look may still have come after what the engine started:
/// a container that sees another volume there is restarted, and one that sees the drive, or of
/// which it cannot be told, is not.
#[tokio::test(start_paused = true)]
async fn only_a_container_seen_to_miss_the_drive_is_restarted_where_the_drive_is_there() {
    for (named, inside, restarted) in [
        ("over-blind", Some("2\n4\n"), true),
        ("over-seeing", Some("9\n4\n"), false),
        ("over-renumbered", Some("70\n71\n"), false),
        ("over-wordless", Some("stat: not found\n"), false),
        ("over-unasked", None, false),
    ] {
        let machine = machine(named, &["jellyfin"], spoke(""), inside);
        let drive = Drive::playing(vec![Presence::On(9)]);

        assert!(guarding(&machine.ctx, &drive).await.is_ok());

        let told = told(&machine.runner);
        assert_eq!(
            told.iter().any(|one| one == "docker restart id-jellyfin"),
            restarted,
            "{named}: {told:?}"
        );
    }
}

/// One that already sees the drive is not restarted again for having been started before it.
#[tokio::test]
async fn a_container_that_sees_the_drive_that_came_late_is_left_alone() {
    let machine = machine("over-again", &["jellyfin"], spoke(""), Some("9\n4\n"));
    Over::services(&machine.ctx, Path::new("/data"), None, recording::WATCH)
        .restart()
        .await;
    assert!(told(&machine.runner).is_empty());
}

/// A drive that does not answer stops and restarts nothing, also where it was away before.
#[tokio::test(start_paused = true)]
async fn a_drive_that_falls_silent_stops_and_restarts_nothing() {
    let machine = machine("over-silent", &["jellyfin"], spoke(""), None);
    let drive = Drive::playing(Vec::new()).slowing(Duration::from_secs(86_400));

    let guarding = guarding(&machine.ctx, &drive);
    let ended = tokio::time::timeout(Duration::from_secs(3_600), guarding).await;

    assert!(ended.is_err(), "it goes on asking");
    assert!(told(&machine.runner).is_empty());
}

/// An engine that does not answer is waited for, however long it takes, and what it then runs
/// over the missing drive is stopped.
#[tokio::test(start_paused = true)]
async fn an_engine_that_answers_late_has_what_it_brought_back_stopped() {
    let mut machine = machine("over-engine-late", &[], spoke(""), None);
    machine.ctx.seams.engine = Arc::new(
        Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy)
            .mounting(&MOUNTS)
            .waking_after(400),
    );
    let began = tokio::time::Instant::now();

    let report = guarding(&machine.ctx, &Drive::playing(Vec::new())).await;

    assert!(
        began.elapsed() >= Duration::from_secs(600),
        "{:?}",
        began.elapsed()
    );
    assert!(report.is_ok_and(|one| one.services == ["jellyfin"]));
}

/// An engine that never answers leaves nothing done, and the guard goes on waiting.
#[tokio::test(start_paused = true)]
async fn an_engine_that_never_answers_leaves_nothing_done() {
    let mut machine = machine("over-engineless", &[], spoke(""), None);
    machine.ctx.seams.engine = Arc::new(Reporting::absent());

    let drive = Drive::playing(Vec::new());
    let guarding = guarding(&machine.ctx, &drive);
    let ended = tokio::time::timeout(Duration::from_secs(3_600), guarding).await;
    assert!(ended.is_err(), "it goes on waiting");

    Over::services(&machine.ctx, Path::new("/data"), None, recording::WATCH)
        .restart()
        .await;
    assert!(told(&machine.runner).is_empty());
}

/// What `stop` over `/data` comes to where the drive answers `looks` in turn.
async fn stopping(machine: &Machine, looks: Vec<Presence>) -> Ended {
    let mine = Some(vec!["jellyfin".to_owned()]);
    Over::services(&machine.ctx, Path::new("/data"), mine, recording::WATCH)
        .stop(&Drive::settling(looks), Duration::from_secs(2))
        .await
}

/// A drive that is back right before the stop has what ran over it restarted, and nothing is
/// stopped.
#[tokio::test(start_paused = true)]
async fn a_drive_that_is_back_before_the_stop_means_a_restart() {
    let machine = machine("over-back", &["jellyfin"], spoke(""), None);

    let ended = stopping(&machine, vec![Presence::On(9)]).await;

    assert!(matches!(ended, Ended::Back(9)));
    assert_eq!(told(&machine.runner), ["docker restart id-jellyfin"]);
}

/// One that is back before the second pass has nothing more stopped, and what was stopped is
/// said.
#[tokio::test(start_paused = true)]
async fn a_drive_that_is_back_between_two_passes_is_not_stopped_over_again() {
    let machine = machine("over-between", &["jellyfin"], spoke(""), None);

    let ended = stopping(&machine, vec![Presence::Gone, Presence::On(9)]).await;

    assert!(matches!(ended, Ended::Stopped(halt) if halt.services == ["jellyfin"]));
    let stops = told(&machine.runner);
    assert_eq!(
        stops
            .iter()
            .filter(|one| *one == "docker stop id-jellyfin")
            .count(),
        1,
        "{stops:?}"
    );
}

/// A drive that was away once and is there again, however the looks between went, has what ran
/// over it restarted before the guard goes on.
#[tokio::test(start_paused = true)]
async fn a_drive_that_was_away_and_is_there_again_means_a_restart() {
    let every = |found: Presence| (0..LOOKS).map(move |_| found);
    let (gone, silent, there) = (Presence::Gone, Presence::Unknown, Presence::On(9));
    let quiet: Vec<Presence> = once(gone).chain(every(silent)).collect();
    let away: Vec<Presence> = once(gone).chain(every(gone)).collect();
    for (named, looks) in [
        ("over-quiet", [quiet.clone(), vec![there]].concat()),
        ("over-still-quiet", [quiet, vec![silent, there]].concat()),
        (
            "over-back-at-the-stop",
            [away.clone(), vec![there]].concat(),
        ),
        (
            "over-quiet-at-the-stop",
            [away, vec![silent, there]].concat(),
        ),
    ] {
        let machine = machine(named, &["jellyfin"], spoke(""), None);

        let report = guarding(&machine.ctx, &Drive::playing(looks)).await;

        assert!(
            report.is_ok_and(|one| one.reason.contains("no longer present")),
            "{named}"
        );
        assert_eq!(
            told(&machine.runner).first().map(String::as_str),
            Some("docker restart id-jellyfin"),
            "{named}"
        );
    }
}

/// A service that takes the library and holds it at a path that is nowhere on this machine is
/// over the missing drive under a name nothing here knows, and is stopped. One whose path is
/// here, does not answer or is not its library is left running, and so is one that keeps a
/// folder of its own where others have the library.
#[tokio::test(start_paused = true)]
async fn a_library_at_a_path_nothing_here_knows_counts_as_over_the_missing_drive() {
    let unheard = "/vm/drives/d/Media";
    let desktop = "/run/desktop/mnt/host/e/Films/New";
    for (service, mounted, there, stopped) in [
        ("jellyfin", (unheard, "/data"), None, true),
        ("caddy", (unheard, "/data"), None, false),
        ("jellyfin", (unheard, "/data/own"), None, false),
        ("jellyfin", (unheard, "/config"), None, false),
        ("jellyfin", (desktop, "/data"), None, true),
        (
            "jellyfin",
            (desktop, "/data"),
            Some(("E:\\Films\\New", Presence::On(4))),
            false,
        ),
        (
            "jellyfin",
            ("/srv/other", "/data"),
            Some(("/srv/other", Presence::On(4))),
            false,
        ),
        (
            "jellyfin",
            ("/srv/other", "/data"),
            Some(("/srv/other", Presence::Unknown)),
            false,
        ),
    ] {
        let mut machine = machine("over-unplaced", &[], spoke(""), None);
        machine.ctx.seams.engine = Arc::new(
            Reporting::holding(&[service], Lifecycle::Running, Health::Healthy)
                .mounting(&[mounted]),
        );
        let mounts = Arc::new(Mounts::default());
        let _ = mounts.mounted("/", Presence::Gone);
        let _ = mounts.mounted("", Presence::Gone);
        if let Some((at, found)) = there {
            let _ = mounts.mounted(at, found);
        }
        machine.ctx.seams.volume = mounts;

        let ended = stopping(&machine, vec![Presence::Gone]).await;

        let halt = match ended {
            Ended::Stopped(halt) => halt,
            Ended::Back(_) | Ended::Quiet => super::Halt::default(),
        };
        assert_eq!(
            !halt.found_nothing(),
            stopped,
            "{service} at {mounted:?}, {there:?}"
        );
        assert_eq!(told(&machine.runner).is_empty(), !stopped, "{service}");
    }
}

/// A service that has only a folder beneath the location is over it as one that has the whole
/// library is: at a stop, and among what is made anew; also where the operator's overlay gave it
/// that folder and Docker names it by a path nothing here knows.
#[tokio::test(start_paused = true)]
async fn a_service_over_a_folder_beneath_the_location_counts_as_over_it() {
    for (source, overlaid) in [("/data/books", false), ("/vm/drives/d/books", true)] {
        let mut machine = machine("over-beneath", &[], spoke(""), None);
        let env = machine.ctx.settings.env_file.clone().unwrap_or_default();
        if overlaid {
            let written = "services:\n  reader:\n    volumes:\n      - /data/books:/books\n";
            assert!(std::fs::write(crate::overlay::at(&env), written).is_ok());
        }
        let mounts = Arc::new(Mounts::default());
        let _ = mounts.mounted("/", Presence::Gone);
        machine.ctx.seams.volume = mounts;
        let holding = |lifecycle| {
            let engine = Reporting::holding(&["reader"], lifecycle, Health::None);
            Arc::new(engine.mounting(&[(source, "/books")]))
        };
        machine.ctx.seams.engine = holding(Lifecycle::Running);
        let mine = Some(vec!["reader".to_owned()]);
        let theirs = Over::services(&machine.ctx, Path::new("/data"), mine, recording::WATCH);
        let gone = Drive::settling(vec![Presence::Gone]);
        let ended = theirs.stop(&gone, Duration::from_secs(2)).await;
        assert!(
            matches!(&ended, Ended::Stopped(halt) if halt.services == ["reader"]),
            "{source}"
        );

        machine.ctx.seams.engine = holding(Lifecycle::Exited);
        let theirs = Over::services(&machine.ctx, Path::new("/data"), None, recording::WATCH);
        theirs.taken_away().await;
        let told = told(&machine.runner);
        assert_eq!(
            told.last().map(String::as_str),
            Some("docker rm id-reader"),
            "{source}"
        );
    }
}

/// What stands stopped over the location is taken away, so what starts it makes it anew; what
/// runs is not, nor is anything where the engine does not answer.
#[tokio::test]
async fn what_stands_stopped_over_the_location_is_taken_away() {
    for (lifecycle, gone) in [(Lifecycle::Exited, true), (Lifecycle::Running, false)] {
        let mut machine = machine("over-anew", &[], spoke(""), None);
        machine.ctx.seams.engine =
            Arc::new(Reporting::holding(&["jellyfin"], lifecycle, Health::None).mounting(&MOUNTS));
        let root = Path::new("/data");
        let theirs = Over::services(&machine.ctx, root, None, recording::WATCH);
        theirs.taken_away().await;
        let taken = told(&machine.runner) == ["docker rm id-jellyfin"];
        assert_eq!(taken, gone, "{lifecycle:?}");

        machine.ctx.seams.engine = Arc::new(Reporting::absent());
        let before = told(&machine.runner).len();
        let theirs = Over::services(&machine.ctx, root, None, recording::WATCH);
        theirs.taken_away().await;
        assert_eq!(told(&machine.runner).len(), before);
    }
}

/// A guard that ended names the command that starts it to somebody who has it installed.
#[tokio::test]
async fn a_guard_that_ended_is_named_only_to_somebody_who_has_it() {
    let named = "lemonfiber hosting install watch";
    for (standing, once_ended) in [
        (Some(Standing::Stopped), Some(named)),
        (Some(Standing::Running), Some(named)),
        (None, None),
    ] {
        let manager = Hosting::with(Manager::Systemd);
        if let Some(standing) = standing {
            manager.hold("watch", Hosting::installed("watch", standing));
        }
        let ctx = machine("over-guard", &[], spoke(""), None).ctx;
        let ctx = ctx.with_hosting(manager);
        assert_eq!(installed(&ctx).await.as_deref(), once_ended);
    }
}

/// An engine that does not say what runs over the missing drive has nothing stopped.
#[tokio::test(start_paused = true)]
async fn an_engine_that_says_nothing_at_the_stop_has_nothing_stopped() {
    let mut machine = machine("over-unlisted", &[], spoke(""), None);
    machine.ctx.seams.engine = Arc::new(Reporting::absent());

    let ended = stopping(&machine, vec![Presence::Gone]).await;

    assert!(matches!(ended, Ended::Quiet));
    assert!(told(&machine.runner).is_empty());
}

/// One that stops answering right before the stop has nothing stopped over it.
#[tokio::test(start_paused = true)]
async fn a_drive_that_says_nothing_before_the_stop_has_nothing_stopped() {
    let machine = machine("over-unsaid", &["jellyfin"], spoke(""), None);

    let ended = stopping(&machine, vec![Presence::Unknown]).await;

    assert!(matches!(ended, Ended::Quiet));
    assert!(told(&machine.runner).is_empty());
}

#[test]
fn the_command_that_starts_it_again_names_the_forms_or_none() {
    let forms = ["tv".to_owned(), "movies".to_owned()];
    assert_eq!(starts_again(&forms), "lemonfiber up tv movies");
    assert_eq!(starts_again(&[]), "lemonfiber up");
}

/// A service at a path nothing here knows is over the location the settings name, and over no
/// other: one guarded from before a move has nothing of it.
#[tokio::test(start_paused = true)]
async fn a_library_at_a_path_nothing_here_knows_is_over_no_location_from_before_a_move() {
    let mut machine = machine("over-moved-from", &[], spoke(""), None);
    machine.ctx.seams.engine = Arc::new(
        Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy)
            .mounting(&[("/vm/drives/d/Media", "/data")]),
    );
    let mounts = Arc::new(Mounts::default());
    machine.ctx.seams.volume = mounts.mounted("/", Presence::Gone);
    let gone = Drive::settling(vec![Presence::Gone]);

    for (root, over) in [("/data", true), ("/before", false)] {
        let mine = Some(vec!["jellyfin".to_owned()]);
        let theirs = Over::services(&machine.ctx, Path::new(root), mine, recording::WATCH);
        let ended = theirs.stop(&gone, Duration::from_secs(2)).await;
        assert!(
            matches!(&ended, Ended::Stopped(halt) if halt.found_nothing() != over),
            "{root}"
        );
    }
}
