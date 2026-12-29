//! A job that runs and no longer wakes is warned about with a command, and that command
//! stops it and starts it on each system lemonfiber hosts on.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_adapters::hosting::launchd::Launchd;
use lemonfiber_adapters::hosting::systemd::Systemd;
use lemonfiber_adapters::hosting::task_scheduler::TaskScheduler;
use lemonfiber_core::app::{dispatch, Command, Ctx, Diagnosing, Hostable, Keeping, Outcome};
use lemonfiber_core::config::Settings;
use lemonfiber_core::doctor::{Narrowing, Verdict};
use lemonfiber_core::ports::{Host, Runner};
use lemonfiber_fixtures::ports::Following;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{spoke, Recording};
use lemonfiber_testing::Holds as _;

/// A machine whose services `hosting` keeps, with its records beneath `scratch`.
fn machine(scratch: Scratch, hosting: Arc<dyn Host>) -> Ctx {
    lemonfiber_testing::a_live_context()
        .clock(Following::started())
        .settings(Settings {
            program: std::env::current_exe().ok(),
            hosted: Some(scratch.join("hosted")),
            env_file: Some(scratch.join(".env")),
            ..Settings::default()
        })
        .build()
        .with_hosting(hosting)
        .holding(scratch)
}

/// The command the doctor gives for the guard, where it warns that it stopped waking.
async fn remedy(ctx: &Ctx) -> Option<String> {
    let asked = Diagnosing {
        narrowing: Narrowing::Check("hosting.watch".to_owned()),
        disruptive: false,
        by_hand: false,
        accept: None,
    };
    let Ok(Outcome::Doctor(report)) = dispatch(Command::Doctor(asked), ctx).await else {
        return None;
    };
    report.findings.into_iter().find_map(|finding| {
        let Verdict::Warn(problem) = finding.verdict else {
            return None;
        };
        assert_eq!(problem.code.as_str(), "HOST-9");
        problem.remedies.first()?.detail.clone()
    })
}

/// Ask for `what`, naming `forms`.
async fn install(ctx: &Ctx, what: Hostable, forms: &[&str]) -> bool {
    let asked = Keeping::Install {
        what,
        forms: forms.iter().map(|form| (*form).to_owned()).collect(),
    };
    dispatch(Command::Hosting(asked), ctx).await.is_ok()
}

/// Where in `seen` a call carrying `word` last came.
fn last(seen: &[Vec<String>], word: &str) -> Option<usize> {
    seen.iter()
        .rposition(|argv| argv.iter().any(|said| said == word))
}

#[tokio::test(start_paused = true)]
async fn the_command_a_late_job_is_warned_with_stops_it_and_starts_it_on_every_system() {
    type Built = fn(&Path, Arc<dyn Runner>) -> Arc<dyn Host>;
    let systems: [(&str, &str, &str, &str, Built); 3] = [
        (
            "macos",
            "state = running",
            "bootout",
            "bootstrap",
            |at, runner| Arc::new(Launchd::over(at.to_path_buf(), runner)),
        ),
        ("linux", "active", "restart", "restart", |at, runner| {
            Arc::new(Systemd::over(at.to_path_buf(), runner))
        }),
        (
            "windows",
            "Status: Running",
            "/End",
            "/Run",
            |at, runner| Arc::new(TaskScheduler::over(at.to_path_buf(), runner)),
        ),
    ];
    for (system, running, stops, starts, built) in systems {
        let scratch = Scratch::named(&format!("hung-{system}"));
        let runner = Arc::new(Recording::answering(Ok(spoke(running))));
        let hosting = built(&scratch, Arc::clone(&runner) as Arc<dyn Runner>);
        let wakes = scratch.join("wakes");
        let ctx = machine(scratch, hosting);
        assert!(install(&ctx, Hostable::Watch, &["tv"]).await, "{system}");
        assert!(std::fs::create_dir_all(&wakes).is_ok());
        let begun = lemonfiber_core::instant::Instant::of(ctx.seams.clock.now()).seconds();
        let kept = format!("{{\"started\":{{\"at\":{begun},\"awake\":0}}}}");
        assert!(std::fs::write(wakes.join("guard.json"), kept).is_ok());
        let late = ctx.with_started(Arc::new(lemonfiber_fixtures::machine::Woken {
            at: None,
            awake: Some(20_000),
            away: Ok(0),
        }));
        tokio::time::sleep(std::time::Duration::from_secs(20_000)).await;

        let command = remedy(&late).await;
        assert_eq!(
            command.as_deref(),
            Some("lemonfiber hosting install watch"),
            "{system}"
        );
        let before = runner.seen().len();
        assert!(install(&late, Hostable::Watch, &[]).await, "{system}");

        let seen = runner.seen().split_off(before);
        let (stopped, started) = (last(&seen, stops), last(&seen, starts));
        assert!(
            stopped.is_some() && stopped <= started,
            "{system}: {seen:?}"
        );
    }
}
