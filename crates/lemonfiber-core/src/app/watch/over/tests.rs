use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::{starts_again, Over};
use crate::app::watch::{recording, supervise, ALREADY_GONE};
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::Problem;
use crate::journal::Kind;
use crate::model::SupervisionReport;
use crate::ports::docker::{ExecOutput, Health, Lifecycle};
use crate::ports::filesystem::Presence;
use crate::ports::process::Output;
use crate::ports::Narrator;
use crate::test_support::{a_context, refused, spoke, Holds as _, Reporting};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::mounted::Drive;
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
        .filter(|argv| !argv.contains("compose"))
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

/// Where nothing runs over it, a guard that begins over a drive that stays away is refused.
#[tokio::test(start_paused = true)]
async fn a_drive_that_stays_away_with_nothing_over_it_begins_no_guard() {
    let machine = machine("over-nothing", &[], spoke(""), None);
    let refused = guarding(&machine.ctx, &Drive::playing(Vec::new()))
        .await
        .err();
    assert_eq!(refused.map(|problem| problem.code), Some(ALREADY_GONE));
    assert!(told(&machine.runner).is_empty());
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

/// An engine that does not say what runs leaves nothing to stop or restart.
#[tokio::test(start_paused = true)]
async fn an_engine_that_does_not_answer_is_waited_for_and_leaves_nothing_done() {
    let mut machine = machine("over-engineless", &[], spoke(""), None);
    machine.ctx.seams.engine = Arc::new(Reporting::absent());
    let refused = guarding(&machine.ctx, &Drive::playing(Vec::new()))
        .await
        .err();
    assert_eq!(refused.map(|problem| problem.code), Some(ALREADY_GONE));

    Over::services(&machine.ctx, Path::new("/data"), None, recording::WATCH)
        .restart()
        .await;
    assert!(told(&machine.runner).is_empty());
}

#[test]
fn the_command_that_starts_it_again_names_the_forms_or_none() {
    let forms = ["tv".to_owned(), "movies".to_owned()];
    assert_eq!(starts_again(&forms), "lemonfiber up tv movies");
    assert_eq!(starts_again(&[]), "lemonfiber up");
}
