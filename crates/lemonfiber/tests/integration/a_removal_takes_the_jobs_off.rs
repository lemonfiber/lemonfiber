//! What a removal of a whole install does with the jobs this machine keeps running for it, on
//! each system lemonfiber hosts on, over a real disk.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_adapters::hosting::launchd::Launchd;
use lemonfiber_adapters::hosting::systemd::Systemd;
use lemonfiber_adapters::hosting::task_scheduler::TaskScheduler;
use lemonfiber_core::app::{dispatch, Command, Hostable, Keeping, Outcome, Removing};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::{Host, Runner};
use lemonfiber_core::stored::{Removal as Forgotten, Stored};
use lemonfiber_core::uninstall::{Item, Removal, Sort, Tier, Uninstall};
use lemonfiber_fixtures::support::{refused, spoke, Recording, Reporting};
use lemonfiber_ports::hosting::{Cadence, Hosted};
use lemonfiber_ports::process::{Failure, Output};

use super::a_backup_holds_what_the_containers_mount::{beneath, taken_off, write, Machine};

/// How one system is driven: what it is, what it says of a job that runs, the word that ends
/// one, how a definition is named, and its manager.
struct System {
    name: &'static str,
    running: &'static str,
    ends: &'static str,
    file: fn(&str) -> String,
    built: fn(PathBuf, Arc<dyn Runner>) -> Arc<dyn Host>,
}

static SYSTEMS: [System; 3] = [
    System {
        name: "macos",
        running: "state = running",
        ends: "bootout",
        file: |name| format!("com.lemonfiber.{name}.plist"),
        built: |at, runner| Arc::new(Launchd::over(at, runner)),
    },
    System {
        name: "linux",
        running: "active",
        ends: "disable",
        file: |name| format!("lemonfiber-{name}.service"),
        built: |at, runner| Arc::new(Systemd::over(at, runner)),
    },
    System {
        name: "windows",
        running: "Status: Running",
        ends: "/End",
        file: |name| format!("lemonfiber-{name}.cmd"),
        built: |at, runner| Arc::new(TaskScheduler::over(at, runner)),
    },
];

/// The programs of a system, whose jobs run until the word that ends one, or `stuck` go on
/// running and are not let go.
struct Programs {
    running: &'static str,
    ends: &'static str,
    stuck: AtomicBool,
    ended: AtomicBool,
}

#[async_trait]
impl Runner for Programs {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        let stuck = self.stuck.load(Ordering::SeqCst);
        if stuck && argv.iter().any(|word| word == "/Delete") {
            return Ok(refused("it is in use"));
        }
        if !stuck && argv.iter().any(|word| word == self.ends) {
            self.ended.store(true, Ordering::SeqCst);
        }
        let ended = self.ended.load(Ordering::SeqCst);
        Ok(spoke(if ended { "" } else { self.running }))
    }
}

/// A whole install on `system`, with the guard, the boot start, the job of one service and the
/// scraper of another installation, and somebody else's file named like a job.
struct Kept {
    machine: Machine,
    jobs: PathBuf,
    programs: Arc<Programs>,
    system: &'static System,
}

impl Kept {
    /// Laid out as `name`, this installation's jobs writing into the directory `through`
    /// makes of the one its data is in.
    async fn over(name: &str, system: &'static System, through: fn(&Path) -> PathBuf) -> Self {
        let mut machine = Machine::laid_out(&format!("{name}-{}", system.name), false);
        let jobs = machine.scratch.path().join("jobs");
        let share = machine.scratch.path().join("share/lemonfiber");
        let programs = Arc::new(Programs {
            running: system.running,
            ends: system.ends,
            stuck: AtomicBool::new(false),
            ended: AtomicBool::new(false),
        });
        let hosting = (system.built)(jobs.clone(), Arc::clone(&programs) as Arc<dyn Runner>);
        machine.ctx.settings.program = std::env::current_exe().ok();
        machine.ctx.settings.hosted = Some(share.join("hosted"));
        machine.ctx = machine.ctx.with_hosting(Arc::clone(&hosting));

        let own = through(&share).join("hosted");
        let rig = machine.scratch.path().join("rig/lemonfiber/hosted");
        for (job, directory) in [
            ("watch", &own),
            ("boot", &own),
            ("run-tidy", &own),
            ("metrics", &rig),
        ] {
            let hosted = Hosted {
                name: job.to_owned(),
                program: PathBuf::from("/nowhere/lemonfiber"),
                arguments: vec![job.to_owned()],
                output: directory.join(format!("{job}.log")),
                about: job.to_owned(),
                cadence: Cadence::Kept,
                ends: false,
            };
            assert!(hosting.place(&hosted).await.is_ok(), "{job}");
        }
        write(
            &jobs.join((system.file)("watch-my-house")),
            "somebody else's",
        );
        programs.ended.store(false, Ordering::SeqCst);
        Self {
            machine,
            jobs,
            programs,
            system,
        }
    }

    /// Whether each of `names` still has its definition.
    fn has(&self, names: &[&str]) -> bool {
        let held = beneath(&self.jobs);
        names
            .iter()
            .all(|name| held.contains(&(self.system.file)(name)))
    }

    /// Whether none of `names` has one.
    fn lacks(&self, names: &[&str]) -> bool {
        names.iter().all(|name| !self.has(&[name]))
    }

    /// The files of the install that are still there.
    fn files(&self) -> bool {
        let root = self.machine.scratch.path();
        root.join("cfg/lemonfiber/.env").exists() && root.join("share/lemonfiber/stack").exists()
    }

    async fn forget(&self, confirm: bool) -> Result<Stored, String> {
        match dispatch(Command::Forget { confirm }, &self.machine.ctx).await {
            Ok(Outcome::Stored(report)) => Ok(report),
            Ok(other) => unreachable!("forgetting answers with itself: {other:?}"),
            Err(problem) => Err(format!(
                "{} {} {} {:?}",
                problem.code.as_str(),
                problem.summary,
                problem.meaning,
                problem.remedies.first().and_then(|one| one.detail.clone())
            )),
        }
    }
}

/// The jobs on the list `report` shows, each with why it stays.
fn listed(report: &Uninstall) -> Vec<(String, Option<String>)> {
    let jobs = report.manifest.items.iter();
    jobs.filter(|item| item.sort == Sort::Job)
        .map(|item: &Item| (item.name.clone(), item.kept.clone()))
        .collect()
}

/// What `report` says went.
fn gone(report: &Uninstall) -> Vec<String> {
    match &report.removal {
        Removal::Complete { gone, .. } | Removal::Partial { gone, .. } => gone.clone(),
        other => unreachable!("nothing was removed: {other:?}"),
    }
}

fn as_it_is(share: &Path) -> PathBuf {
    share.to_path_buf()
}

#[tokio::test]
async fn removing_the_configuration_takes_this_installations_jobs_off_and_no_other() {
    for system in &SYSTEMS {
        let kept = Kept::over("jobs-off", system, as_it_is).await;
        let report = taken_off(&kept.machine, Tier::Configuration).await;

        let on = system.name;
        assert!(kept.lacks(&["watch", "boot", "run-tidy"]), "{on}");
        assert!(kept.has(&["metrics", "watch-my-house"]), "{on}");
        assert!(!kept.files(), "{on}");
        let went = gone(&report);
        for job in ["watch", "boot", "run-tidy"] {
            assert!(went.contains(&job.to_owned()), "{on}: {went:?}");
        }

        let named = listed(&report);
        assert_eq!(named.len(), 4, "{on}: {named:?}");
        let rig = kept.machine.scratch.path().join("rig/lemonfiber");
        for (job, why) in named {
            let why = why.unwrap_or_default();
            let theirs = job == "metrics";
            assert_eq!(!why.is_empty(), theirs, "{on}: {job}: {why}");
            assert!(
                !theirs
                    || (why.contains(&rig.display().to_string())
                        && why.contains("lemonfiber hosting remove metrics")),
                "{on}: {why}"
            );
        }
    }
}

/// The directory an install keeps its data in may be reached through a link, and its jobs be
/// written with the one or the other.
#[cfg(unix)]
#[tokio::test]
async fn a_job_written_through_a_link_is_this_installations_all_the_same() {
    fn linked(share: &Path) -> PathBuf {
        let link = share.with_file_name("linked");
        assert!(std::os::unix::fs::symlink(share, &link).is_ok());
        link
    }
    for system in &SYSTEMS {
        let kept = Kept::over("jobs-linked", system, linked).await;
        let _ = taken_off(&kept.machine, Tier::Configuration).await;
        assert!(
            kept.lacks(&["watch", "boot", "run-tidy"]) && kept.has(&["metrics"]),
            "{}",
            system.name
        );
    }
}

#[tokio::test]
async fn a_job_that_will_not_come_off_is_named_and_stops_forgetting_before_a_file_goes() {
    for system in &SYSTEMS {
        let on = system.name;
        let kept = Kept::over("jobs-stuck", system, as_it_is).await;
        kept.programs.stuck.store(true, Ordering::SeqCst);

        let said = kept.forget(true).await.err().unwrap_or_default();
        assert!(said.contains("KEPT-3"), "{on}: {said}");
        assert!(
            said.contains("lemonfiber hosting remove boot"),
            "{on}: {said}"
        );
        assert!(kept.files(), "{on}");
        assert!(kept.has(&["watch", "boot", "run-tidy"]), "{on}");

        let report = taken_off(&kept.machine, Tier::Configuration).await;
        let Removal::Partial { left, .. } = &report.removal else {
            unreachable!("{on}: a job stayed: {:?}", report.removal)
        };
        assert!(
            left.iter()
                .any(|one| one.by_hand == "lemonfiber hosting remove run-tidy"),
            "{on}: {left:?}"
        );
        assert!(!kept.files(), "{on}");

        kept.programs.stuck.store(false, Ordering::SeqCst);
        let boot = Keeping::Remove {
            what: Hostable::Boot,
        };
        let run = Keeping::RemoveRun {
            service: "tidy".to_owned(),
        };
        for asked in [boot, run] {
            let taken = dispatch(Command::Hosting(asked), &kept.machine.ctx).await;
            assert!(taken.is_ok(), "{on}: {taken:?}");
        }
        assert!(kept.lacks(&["boot", "run-tidy"]), "{on}");
        assert!(!kept.machine.scratch.path().join("cfg/lemonfiber").exists());
    }
}

#[tokio::test]
async fn forgetting_names_the_jobs_and_takes_them_off() {
    for system in &SYSTEMS {
        let on = system.name;
        let kept = Kept::over("jobs-forgotten", system, as_it_is).await;

        let shown = kept.forget(false).await.ok().and_then(|report| report.jobs);
        let shown = shown.unwrap_or_default();
        let theirs = shown.iter().filter(|job| job.kept.is_some()).count();
        assert_eq!((shown.len(), theirs), (4, 1), "{on}: {shown:?}");
        assert!(kept.has(&["watch", "boot", "run-tidy"]), "{on}");

        let done = kept.forget(true).await;
        assert!(
            matches!(&done, Ok(report) if matches!(report.removal, Forgotten::Done { .. })),
            "{on}: {done:?}"
        );
        assert!(kept.lacks(&["watch", "boot", "run-tidy"]), "{on}");
        assert!(kept.has(&["metrics", "watch-my-house"]), "{on}");
        assert!(!kept.files(), "{on}");
    }
}

/// Where the settings stay the jobs stay, and the one that brings the stack back is told that
/// it was stopped on purpose, also where the stop itself did not work.
#[tokio::test]
async fn every_other_removal_leaves_the_jobs_and_a_stack_that_stays_stopped() {
    let system = &SYSTEMS[0];
    for (tier, works) in [
        (Tier::Stop, true),
        (Tier::Stop, false),
        (Tier::Services, true),
        (Tier::Services, false),
        (Tier::Media, true),
    ] {
        let on = format!("{} {works}", tier.name());
        let name = format!("jobs-stay-{}-{works}", tier.name());
        let mut kept = Kept::over(&name, system, as_it_is).await;
        let said = if works {
            spoke("")
        } else {
            let engine = Reporting::holding(&["sonarr"], Lifecycle::Running, Health::None);
            kept.machine.ctx.seams.engine = Arc::new(engine);
            refused("no space left")
        };
        kept.machine.ctx.seams.runner = Arc::new(Recording::answering(Ok(said)));

        let report = taken_off(&kept.machine, tier).await;

        assert!(kept.has(&["watch", "boot", "run-tidy", "metrics"]), "{on}");
        let named = listed(&report);
        assert_eq!(named.len(), 2, "{on}: {named:?}");
        assert!(
            named.iter().all(|(_, why)| why
                .as_ref()
                .is_some_and(|why| why.contains("starts nothing until you start"))),
            "{on}: {named:?}"
        );
        let settings = kept.machine.scratch.path().join("cfg/lemonfiber");
        let answer = std::fs::read_to_string(settings.join("autostart.json"));
        assert!(
            answer.is_ok_and(|text| text.contains("\"halted\":true")),
            "{on}"
        );
        if let Removal::Partial { left, .. } = &report.removal {
            assert!(
                left.iter()
                    .any(|one| one.why.contains("still running: sonarr")),
                "{on}: {left:?}"
            );
        } else {
            assert!(works, "{on}: {:?}", report.removal);
        }
    }
}

/// A run of a service on its schedule that does not end refuses a removal of the files before
/// anything is stopped: every job stays, and so does what the one that brings the stack back
/// goes by.
#[tokio::test(start_paused = true)]
async fn a_run_that_does_not_end_leaves_the_jobs_and_the_answer_they_go_by() {
    let system = &SYSTEMS[0];
    let mut kept = Kept::over("jobs-behind-a-run", system, as_it_is).await;
    let run = Reporting::holding(&["tidy"], Lifecycle::Running, Health::None).running_once();
    kept.machine.ctx.seams.engine = Arc::new(run);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    kept.machine.ctx.seams.runner = Arc::clone(&runner) as Arc<dyn Runner>;
    let answer = kept.machine.scratch.path();
    let answer = answer.join("cfg/lemonfiber/autostart.json");
    let recorded = r#"{"on_boot":true,"halted":false}"#;
    write(&answer, recorded);

    for tier in [Tier::Configuration, Tier::Media] {
        let on = tier.name();
        let read = dispatch(
            Command::Uninstall(Removing::surveying(tier)),
            &kept.machine.ctx,
        )
        .await;
        let Ok(Outcome::Uninstall(read)) = read else {
            unreachable!("{on}: the removal was not read: {read:?}")
        };
        let asked = Removing::surveying(tier)
            .confirmed(true)
            .agreeing((tier == Tier::Media).then_some(read.manifest.agreement));
        let refused = dispatch(Command::Uninstall(asked), &kept.machine.ctx).await;
        assert_eq!(
            refused.err().map(|problem| problem.code.as_str()),
            Some("LIFE-22"),
            "{on}"
        );
    }
    let said = kept.forget(true).await.err().unwrap_or_default();
    assert!(said.starts_with("LIFE-22"), "{said}");

    assert!(kept.has(&["watch", "boot", "run-tidy", "metrics"]));
    assert!(kept.files());
    let after = std::fs::read_to_string(&answer);
    assert_eq!(after.ok().as_deref(), Some(recorded));
    let asked = runner.seen();
    assert!(
        !asked.iter().flatten().any(|word| word == "stop"),
        "{asked:?}"
    );
}

/// Once only the backups are left, a job that still stands is named and taken off, and they
/// are not said to be all there is while it does.
#[tokio::test]
async fn a_job_left_beside_the_backups_is_found_by_the_next_removal() {
    let system = &SYSTEMS[1];
    let kept = Kept::over("jobs-after", system, as_it_is).await;
    kept.programs.stuck.store(true, Ordering::SeqCst);
    let _ = taken_off(&kept.machine, Tier::Configuration).await;
    let mut kept = kept;
    let engine = Reporting::holding(&[], Lifecycle::Exited, Health::None);
    kept.machine.ctx.seams.engine = Arc::new(engine);

    let shown = kept.forget(false).await;
    assert!(
        shown
            .as_ref()
            .is_ok_and(|report| report.only_backups.is_none()),
        "{shown:?}"
    );
    kept.programs.stuck.store(false, Ordering::SeqCst);

    let report = taken_off(&kept.machine, Tier::Configuration).await;
    assert!(report
        .manifest
        .backups
        .as_ref()
        .is_some_and(|left| !left.alone));
    assert_eq!(gone(&report), ["boot", "run-tidy", "watch"]);
    assert!(kept.lacks(&["watch", "boot", "run-tidy"]));

    let shown = kept.forget(false).await;
    assert!(shown.is_ok_and(|report| report.only_backups.is_some()));
}
