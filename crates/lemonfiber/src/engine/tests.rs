use crate::exit::{shown, success};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lemonfiber_core::config::Settings;
use lemonfiber_core::ports::docker::{Engine, Health, Lifecycle, LogLine, LogQuery, Stream};
use lemonfiber_core::ports::process::Output;
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::support::{Question, Reporting, Scripted};
use lemonfiber_testing::torrent;

use lemonfiber_core::app::{Halting, Restarting, Teardown, Waiting, claimed, released};
use lemonfiber_core::stack::compose::Action;

use lemonfiber_core::model::kind;

use super::{
    Command, Ctx, Outcome, emit_line, pull, pull_showing, stopped_by, stream, would_interrupt,
};

/// An engine that answers nothing, which is all these paths ask of it.
fn absent() -> Reporting {
    Reporting::absent().refusing(&[Question::Exec, Question::Stats])
}

/// An engine that answers: one log line, and nothing running.
fn talking() -> Reporting {
    quiet().with_line(LogLine {
        service: "sonarr".to_owned(),
        stream: Stream::Stdout,
        line: "started".to_owned(),
        stamped: None,
    })
}

/// An engine that answers with no log lines at all.
fn quiet() -> Reporting {
    Reporting::holding(&[], Lifecycle::Running, Health::Healthy)
        .refusing(&[Question::Exec, Question::Stats])
}

static CONTEXTS: AtomicUsize = AtomicUsize::new(0);

fn ctx(status: i32, stdout: &'static str) -> Ctx {
    let made = CONTEXTS.fetch_add(1, Ordering::Relaxed);
    let dir = lemonfiber_fixtures::scratch::Scratch::named(&format!("engine-{made}"));
    let _ = std::fs::create_dir_all(&dir);
    let settings = Settings {
        stack_dir: Some(dir.to_path_buf()),
        ..Settings::default()
    };
    lemonfiber_testing::a_context()
        .runner(Arc::new(Scripted(Ok(Output {
            status: Some(status),
            stdout: stdout.to_owned(),
            stderr: String::new(),
        }))))
        .engine(Arc::new(absent()))
        .clock(Arc::new(lemonfiber_adapters::System))
        .over(Source::Embedded(&lemonfiber::carried::STACK))
        .settings(settings)
        .holding(dir)
        .build()
}

/// A clean exit, as it reads.
///
/// On a paused clock, because a pull that cannot have the stack now waits for it
/// rather than being turned away, and the wait it eventually gives up on is five
/// minutes long. The runtime advances its own timers the moment nothing is ready,
/// so what is asserted is the end of the wait rather than the sitting through it.
#[tokio::test(start_paused = true)]
async fn a_pull_waits_for_the_stack_and_is_refused_when_the_wait_runs_out() {
    let mut ctx = ctx(0, "pulled");
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("pull-lock");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::create_dir_all(&dir);
    ctx.settings.env_file = Some(dir.join(".env"));

    let held = claimed(&ctx, Action::Up.name()).await;
    assert!(held.is_ok(), "nothing held it, so the first run took it");

    let code = pull(&ctx, &["tv".to_owned()], false).await;

    assert_ne!(
        format!("{code:?}"),
        success(),
        "a pull asked for on its own is a lifecycle operation, so a stack \
         somebody else is working on is one it waits for and then reports"
    );

    if let Ok(claim) = held {
        released(claim).await;
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_pull_that_the_engine_refuses_is_not_a_success() {
    let forms = vec!["tv".to_owned()];
    assert_ne!(
        format!("{:?}", pull(&ctx(1, ""), &forms, false).await),
        success()
    );
    // As JSON it still reports rather than printing prose.
    assert_ne!(
        format!("{:?}", pull(&ctx(1, ""), &forms, true).await),
        success()
    );
}

#[tokio::test]
async fn a_pull_that_completes_lets_the_caller_go_on() {
    let forms = vec!["tv".to_owned()];
    assert!(pull_showing(&ctx(0, "pulled"), &forms, false).await.is_ok());
    // A rehearsal shows the command rather than fetching anything.
    let mut rehearsing = ctx(0, "");
    rehearsing.dry_run = true;
    assert!(pull_showing(&rehearsing, &forms, false).await.is_ok());
}

#[tokio::test]
async fn a_pull_that_failed_stops_what_it_was_for() {
    // Starting against images that never arrived is worse than not starting.
    let forms = vec!["tv".to_owned()];
    assert!(pull_showing(&ctx(1, ""), &forms, false).await.is_err());
}

#[test]
fn both_shapes_a_pull_line_takes_are_reachable() {
    // Both are exercised for their own sake: a person reads one, a script the
    // other, and neither should ever be handed the wrong shape.
    emit_line(kind::PULL, "Pulling sonarr", false);
    emit_line(kind::PULL, "Pulling sonarr", true);
}

/// A context whose engine answers, for the paths that need one to.
fn answering() -> Ctx {
    let mut ctx = ctx(0, "");
    ctx.seams.engine = Arc::new(talking());
    ctx
}

#[tokio::test]
async fn streaming_reads_each_line_for_a_person_and_for_a_script() {
    // Both shapes, because a person reads one and a script the other.
    assert_eq!(
        format!(
            "{:?}",
            stream(&answering(), &[], &[], false, 10, false).await
        ),
        success()
    );
    assert_eq!(
        format!(
            "{:?}",
            stream(&answering(), &[], &[], false, 10, true).await
        ),
        success()
    );
}

#[tokio::test]
async fn a_stack_that_said_nothing_says_so_rather_than_printing_emptiness() {
    let mut ctx = ctx(0, "");
    ctx.seams.engine = Arc::new(quiet());
    assert_eq!(
        format!("{:?}", stream(&ctx, &[], &[], false, 10, false).await),
        success()
    );
    // Asked for as JSON, silence is simply no lines rather than a note.
    assert_eq!(
        format!("{:?}", stream(&ctx, &[], &[], false, 10, true).await),
        success()
    );
    assert!(quiet().exec("c", &[]).await.is_err());
    assert!(quiet().stats("p").await.is_err());
}

#[tokio::test]
async fn a_pull_that_worked_reports_it() {
    let forms = vec!["tv".to_owned()];
    assert_eq!(
        format!("{:?}", pull(&ctx(0, "pulled"), &forms, false).await),
        success()
    );
}

#[tokio::test]
async fn a_rehearsed_pull_that_cannot_be_described_is_reported() {
    // No stack to describe the command against, so there is nothing to show.
    let mut rehearsing = ctx(0, "");
    rehearsing.dry_run = true;
    rehearsing.settings.stack_dir = None;
    let refused = pull_showing(&rehearsing, &["tv".to_owned()], false).await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn the_capabilities_these_reads_never_ask_for_answer_that_plainly() {
    let engine = absent();
    assert!(engine.list("p").await.is_err());
    assert!(talking().list("p").await.is_ok());
    assert!(quiet().list("p").await.is_ok());
    assert!(engine.exec("c", &[]).await.is_err());
    assert!(engine.stats("p").await.is_err());
    assert!(engine.logs("p", &[], LogQuery::recent(10)).await.is_err());
    assert!(talking().exec("c", &[]).await.is_err());
    assert!(talking().stats("p").await.is_err());
}

#[tokio::test]
async fn streaming_logs_from_a_stack_that_is_not_there_is_not_a_success() {
    let code = stream(&ctx(1, ""), &[], &[], false, 10, false).await;
    assert_ne!(shown(code), success());
}

/// The downloads carrying out `command` interrupts on a stack whose torrent client, in the
/// `dl` form, is carrying one, by name.
async fn named_beforehand(name: &str, command: Command) -> Vec<String> {
    let env =
        lemonfiber_fixtures::scratch::Scratch::unmade(&format!("interrupts-{name}")).within(".env");
    let ctx = lemonfiber_testing::a_context()
        .filesystem(lemonfiber_fixtures::files::Files::empty())
        .images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .settings(Settings {
            protocols: lemonfiber_core::config::Protocols::both(),
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .holding(env)
        .build()
        .with_http(lemonfiber_fixtures::http::Fake::by_path(vec![
            torrent::transfers(&[torrent::carrying()]),
        ]))
        .with_patience(std::time::Duration::ZERO);
    let ctx = torrent::reaching_theirs(ctx, &["dl"]);

    let read = would_interrupt(&ctx, &command).await;
    read.downloads.into_iter().map(|one| one.name).collect()
}

/// A restart names what it interrupts, by the form it restarts and by the service, and no
/// other command is asked about.
#[tokio::test]
async fn a_restart_names_each_download_it_interrupts() {
    let restarting = |services: &[&str]| {
        Command::Restart(Restarting {
            forms: vec!["dl".to_owned()],
            services: services.iter().map(|one| (*one).to_owned()).collect(),
            offer: None,
        })
    };

    let whole = named_beforehand("restart", restarting(&[])).await;
    let client = named_beforehand("restart-one", restarting(&[torrent::THEIR_CLIENT])).await;
    let another = named_beforehand("restart-other", restarting(&["sonarr"])).await;
    let version = named_beforehand("version", Command::Version).await;

    assert_eq!(whole, vec![torrent::CARRIED]);
    assert_eq!(client, vec![torrent::CARRIED]);
    assert!(another.is_empty(), "{another:?}");
    assert!(version.is_empty(), "{version:?}");
}

/// A stop names what it interrupts, by the form it takes down and by the service it halts.
#[tokio::test]
async fn a_stop_names_each_download_it_interrupts() {
    let halting = |service: &str| {
        Command::Halt(Halting {
            forms: vec!["dl".to_owned()],
            services: vec![service.to_owned()],
            wait: Waiting::Never,
        })
    };
    let down = Command::Down(Teardown {
        forms: vec!["dl".to_owned()],
        wait: Waiting::Never,
    });

    let whole = named_beforehand("down", down).await;
    let client = named_beforehand("halt-one", halting(torrent::THEIR_CLIENT)).await;
    let another = named_beforehand("halt-other", halting("sonarr")).await;

    assert_eq!(whole, vec![torrent::CARRIED]);
    assert_eq!(client, vec![torrent::CARRIED]);
    assert!(another.is_empty(), "{another:?}");
}

/// A switch names what it interrupts in what it leaves behind, and nothing where it keeps
/// the download client running.
#[tokio::test]
async fn a_switch_names_each_download_in_what_it_leaves_behind() {
    let switching = |form: &str| Command::Switch {
        forms: vec![form.to_owned()],
        offer: None,
    };

    let leaving = named_beforehand("switch-off", switching("tv")).await;
    let keeping = named_beforehand("switch-to", switching("dl")).await;

    assert_eq!(leaving, vec![torrent::CARRIED]);
    assert!(keeping.is_empty(), "{keeping:?}");
}

/// A switch only read stops what it would leave behind, and one carried out has stopped it.
#[test]
fn a_rehearsed_switch_would_stop_what_it_leaves_behind() {
    let stopped = |rehearsed| {
        let mut report = crate::render::fixtures::a_lifecycle(
            "switch",
            crate::render::fixtures::a_plan("tv", Vec::new()),
        );
        report.rehearsed = rehearsed;
        report.restarts = vec!["gluetun".to_owned()];
        report.switched = Some(lemonfiber_core::model::Switched {
            stopped: vec!["qbittorrent".to_owned()],
            started: vec!["sonarr".to_owned()],
            kept: Vec::new(),
            stop_command: None,
        });
        stopped_by(&Outcome::from(report))
    };

    assert_eq!(stopped(true), ["gluetun", "qbittorrent"]);
    assert_eq!(stopped(false), ["gluetun"]);
}
