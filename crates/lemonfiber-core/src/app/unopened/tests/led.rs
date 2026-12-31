//! What root, and whoever else, does over a record of root's in the operator's directory.

use std::os::unix::fs::{chown, MetadataExt as _, PermissionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;

use crate::app::command::Diagnosing;
use crate::app::{dispatch, Command, Ctx, Outcome};
use crate::companion::served::Served;
use crate::config::paths::Paths;
use crate::config::{store, Settings, Surroundings};
use crate::doctor::{Narrowing, Verdict};
use crate::error::codes::config::LEFT_BY_ROOT;
use crate::error::{Diagnose as _, Problem};
use crate::test_support::a_context;

/// The user and group the configuration belongs to.
const OPERATOR: (u32, u32) = (1000, 1001);

/// What an earlier run with sudo left in a record.
const BEFORE: &str = "{\"kept\":\"before\"}";

/// The directories of an installation, the operator's where root runs this, and whether it does.
fn laid_out(name: &str) -> (Scratch, Paths, bool) {
    let dir = Scratch::unmade(name);
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let mut as_root = false;
    let made = [paths.companion(), paths.stack(), paths.playback()];
    let own = [paths.config_dir(), paths.data_dir()];
    for own in own.into_iter().chain(made.iter().map(PathBuf::as_path)) {
        assert!(std::fs::create_dir_all(own).is_ok());
        as_root = std::fs::metadata(own).is_ok_and(|found| found.uid() == 0);
        if as_root {
            assert!(chown(own, Some(OPERATOR.0), Some(OPERATOR.1)).is_ok());
        }
    }
    (dir, paths, as_root)
}

/// A context of that installation, heard by `heard`.
fn ctx(paths: &Paths, heard: &Arc<Heard>) -> Ctx {
    a_context()
        .settings(Settings {
            env_file: Some(paths.env_file()),
            stack_dir: Some(paths.stack()),
            companion: Some(paths.companion()),
            ..Settings::default()
        })
        .build()
        .with_narrator(heard.clone())
}

/// Every record lemonfiber keeps in a file of its own.
fn records(paths: &Paths) -> Vec<PathBuf> {
    vec![
        paths.env_file(),
        paths.journal(),
        paths.outbound(),
        paths.setup_progress(),
        paths.baseline(),
        paths.gate_read(),
        paths.acknowledged(),
        paths.notifications(),
        paths.watcher(),
        paths.bandwidth(),
        paths.accepted(),
        paths.cover_hosts(),
        paths.asking_faults(),
        paths.forwarded(),
        paths.healing(),
        paths.outbox(),
        paths.halted(),
        paths.unconnected(),
        paths.device_keys(),
        paths.device_key_metadata(),
        paths.push_endpoints(),
        paths.keys(),
        paths.keys_used(),
        paths.held_back(),
        paths.repairs(),
        paths.grants(),
        paths.tuned(),
        paths.conditions(),
        paths.updates(),
        paths.admission(),
        paths.settings(),
        paths.secrets(),
        paths.materialised(),
        paths.autostart(),
        paths.config_dir().join(crate::config::paths::PLUGINS),
        paths.config_dir().join(crate::config::paths::RUN_VERDICTS),
        paths.config_dir().join(crate::app::engine::LOCKFILE),
        paths.companion().join("stack"),
        paths.config_dir().join(crate::overlay::FILE),
        paths.grants().with_file_name("grants.json.lock"),
        paths.playback().join("2026-12-31.json"),
        paths.stack().join(crate::project::FILE),
        paths.stack().join(crate::project::LABELS),
        paths.stack().join(".env"),
        paths.config_dir().join("stack-listener.serving.lock"),
        paths.config_dir().join("stack-listener.acting.lock"),
        paths.data_dir().join("checkouts"),
    ]
}

/// Every record of root's in the operator's directory stops whatever acts before it begins, root
/// serving the surface among them, and stays byte for byte as it is; no write goes over it, and
/// none is taken for a record that is not there.
#[tokio::test]
async fn no_record_of_roots_is_taken_for_none_or_written_over() {
    let (_dir, paths, as_root) = laid_out("unopened-each");
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&paths, &heard);
    for record in records(&paths) {
        assert!(std::fs::write(&record, BEFORE).is_ok(), "{record:?}");

        if as_root {
            for acts in [
                Command::AtBoot,
                Command::Served(Served {
                    port: 0,
                    encrypted: false,
                    network: false,
                }),
            ] {
                let stopped = dispatch(acts, &ctx).await.err();
                let stopped = stopped.unwrap_or_else(|| unreachable!("{record:?} stopped nothing"));
                assert_eq!(stopped.code, LEFT_BY_ROOT, "{record:?}: {stopped:?}");
                let typed = typed(&stopped);
                let gives = typed.first().is_some_and(|one| {
                    one.starts_with("sudo chown -h 1000:1001 ")
                        && one.ends_with(&*record.file_name().unwrap_or_default().to_string_lossy())
                });
                assert!(gives, "{record:?}: {typed:?}");
                let last = typed.last().map(String::as_str);
                assert_eq!(last, Some("lemonfiber doctor"), "{record:?}");
            }
            assert!(store::text(&record).is_err(), "{record:?}");
        }
        let written = store::write(&record, "after");
        assert_eq!(written.is_err(), as_root, "{record:?}: {written:?}");

        let held = std::fs::read_to_string(&record).ok();
        let kept = if as_root { BEFORE } else { "after" };
        assert_eq!(held.as_deref(), Some(kept), "{record:?}");
        assert!(std::fs::remove_file(&record).is_ok());
    }
}

/// A read goes on over a record of root's and says that it may leave something out.
#[tokio::test]
async fn a_read_over_a_record_of_roots_says_that_it_may_leave_something_out() {
    let (_dir, paths, as_root) = laid_out("unopened-read");
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&paths, &heard);
    assert!(std::fs::write(paths.grants(), BEFORE).is_ok());

    let read = dispatch(Command::Glossary, &ctx).await;

    assert!(read.is_ok());
    let warned = heard.said().iter().any(|line| line.contains("doctor"));
    assert_eq!(warned, as_root, "{:?}", heard.said());
}

/// Every command `problem` names.
fn typed(problem: &Problem) -> Vec<String> {
    let remedies = problem.remedies.iter();
    remedies.filter_map(|one| one.detail.clone()).collect()
}

/// Every command the doctor gives in `ctx` over what is root's.
async fn told(ctx: &Ctx) -> Vec<String> {
    let asked = Diagnosing {
        narrowing: Narrowing::Check("config.left-by-root".to_owned()),
        disruptive: false,
        accept: None,
    };
    let told = dispatch(Command::Doctor(asked), ctx).await;
    let Ok(Outcome::Doctor(report)) = told else {
        unreachable!("the doctor answers: {told:?}");
    };
    let failed = report.findings.iter().filter_map(|one| match &one.verdict {
        Verdict::Fail(problem) => Some(typed(problem)),
        _ => None,
    });
    failed.flatten().collect()
}

/// `ctx` reading its settings from `paths` again as each command begins, before anything else.
fn rereading(ctx: Ctx, paths: &Paths) -> Ctx {
    ctx.surrounded_by(Surroundings {
        paths: Some(paths.clone()),
        ..Surroundings::default()
    })
}

/// The doctor answers with what gives a settings file of root's back, though nothing else can be
/// asked over it.
#[tokio::test]
async fn the_doctor_gives_back_a_settings_file_nothing_can_be_read_past() {
    let (_dir, paths, as_root) = laid_out("unopened-doctor");
    let ctx = rereading(ctx(&paths, &Arc::new(Heard::default())), &paths);
    assert!(std::fs::write(paths.env_file(), "TZ=UTC\n").is_ok());

    let commands = told(&ctx).await;

    let gives = commands
        .iter()
        .any(|one| one.starts_with("sudo chown -h 1000:1001 ") && one.contains("/.env"));
    assert_eq!(gives, as_root, "{commands:?}");
}

/// Where [`whoever_is_shut_out_is_told_what_gives_it_back`] finds the installation it is shut out
/// of.
const SHUT_OUT: &str = "LEMONFIBER_TESTED_SHUT_OUT";

/// Run by [`a_closed_file_or_directory_of_roots_is_given_back_by_name`] as the operator: whatever
/// acts stops, and the doctor answers, each with the command that gives the configuration
/// directory or the settings in it back.
#[tokio::test]
async fn whoever_is_shut_out_is_told_what_gives_it_back() {
    let Some(at) = std::env::var_os(SHUT_OUT).map(PathBuf::from) else {
        return;
    };
    let paths = Paths::rooted(&at.join("config"), &at.join("data"));
    let ctx = rereading(ctx(&paths, &Arc::new(Heard::default())), &paths);
    let shut = std::fs::read_dir(paths.config_dir()).is_err();
    let ending = if shut { "/config" } else { "/config/.env" };
    let gives = |typed: &[String]| {
        let named = typed.iter().filter(|one| one.ends_with(ending));
        named
            .filter(|one| one.starts_with("sudo chown -h "))
            .count()
    };

    let stopped = dispatch(Command::AtBoot, &ctx).await.err();
    let unread = ctx.as_it_stands(true).await.err();

    for problem in [stopped, unread] {
        let problem = problem.unwrap_or_else(|| unreachable!("nothing stopped at {ending}"));
        assert_eq!(problem.code, LEFT_BY_ROOT);
        assert_eq!(gives(&typed(&problem)), 1, "{problem:?}");
    }
    let commands = told(&ctx).await;
    assert_eq!(gives(&commands), 1, "{commands:?}");
    let shown = commands.into_iter().find(|one| one.ends_with(ending));
    assert!(std::fs::write(at.join("typed"), shown.unwrap_or_default()).is_ok());
}

/// A settings file of root's, and a configuration directory of root's nobody else may enter, are
/// each given back by name to the operator, who here is whoever built this program: the commands
/// shown, typed one after another, leave neither root's.
#[tokio::test]
async fn a_closed_file_or_directory_of_roots_is_given_back_by_name() {
    let (dir, paths, as_root) = laid_out("unopened-shut");
    let program = std::env::current_exe().unwrap_or_default();
    let operator = std::fs::metadata(&program)
        .map(|found| (found.uid(), found.gid()))
        .ok()
        .filter(|(user, _)| *user != 0)
        .unwrap_or(OPERATOR);
    let whose = |at: &Path| std::fs::metadata(at).map(|found| (found.uid(), found.gid()));
    let given = |at: &Path, to: (u32, u32), mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        assert!(chown(at, Some(to.0), Some(to.1)).is_ok());
        assert!(std::fs::set_permissions(at, mode).is_ok());
    };
    assert!(std::fs::write(paths.env_file(), "TZ=UTC\n").is_ok());
    let cases = [(operator, 1), ((0, 0), 2)];
    for (configuration, rounds) in cases.into_iter().filter(|_| as_root) {
        for own in [dir.path(), paths.data_dir(), &paths.stack()] {
            given(own, operator, 0o755);
        }
        given(&paths.env_file(), (0, 0), 0o600);
        given(paths.config_dir(), configuration, 0o700);

        for round in 0..rounds {
            let ran = std::process::Command::new(&program)
                .args(["--exact", "--nocapture"])
                .arg("app::unopened::tests::led::whoever_is_shut_out_is_told_what_gives_it_back")
                .env(SHUT_OUT, dir.path())
                .uid(operator.0)
                .gid(operator.1)
                .output();
            let said = ran.map(|ran| (ran.status.success(), String::from_utf8(ran.stdout)));
            let passed = matches!(&said, Ok((true, Ok(said))) if said.contains("1 passed"));
            assert!(passed, "{configuration:?}, {round}: {said:?}");

            let typed = std::fs::read_to_string(dir.path().join("typed")).unwrap_or_default();
            let line = typed.strip_prefix("sudo ").unwrap_or_default();
            let ran = std::process::Command::new("sh").args(["-c", line]).status();
            assert!(ran.is_ok_and(|ran| ran.success()), "{typed}");
        }

        for own in [paths.config_dir(), &paths.env_file()] {
            assert_eq!(whose(own).ok(), Some(operator), "{own:?}");
        }
    }
}

/// What a service keeps beneath the stack directory stops nothing and is never given away, closed
/// to everybody but root as it is; what lemonfiber shipped there does and is.
#[tokio::test]
async fn a_services_file_of_roots_stops_nothing_and_is_never_given_away() {
    let (_dir, paths, as_root) = laid_out("unopened-services");
    let ctx = rereading(ctx(&paths, &Arc::new(Heard::default())), &paths);
    assert!(store::write(&paths.env_file(), "TZ=UTC\n").is_ok());
    let mut shipped = crate::materialised::Materialised::new();
    for one in ["config/sonarr/seeded.xml", "sonarr.yml"] {
        shipped.record(one, 1);
    }
    let kept = crate::app::record::keep(Some(&paths.materialised()), &shipped);
    assert!(kept.is_ok(), "{kept:?}");
    let written = |within: &str| {
        let at = paths.stack().join(within);
        let above = at
            .parent()
            .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok());
        assert!(above && std::fs::write(at, "held").is_ok(), "{within}");
    };
    for theirs in [
        "traefik/acme.json",
        "config/sonarr/seeded.xml",
        "config/komga/db",
    ] {
        written(theirs);
    }

    assert!(super::super::refused(&ctx).await.is_empty());
    let commands = told(&ctx).await;
    assert!(commands.is_empty(), "{commands:?}");

    written("sonarr.yml");

    let refused = super::super::refused(&ctx).await;
    assert_eq!(refused.len(), usize::from(as_root), "{refused:?}");
    let commands = told(&ctx).await;
    let gives = commands
        .iter()
        .any(|one| one.ends_with("/stack/sonarr.yml"));
    assert_eq!(gives, as_root, "{commands:?}");
}

/// What another run gives to its owner a moment after it made it stops nothing.
#[tokio::test]
async fn a_file_that_is_given_to_its_owner_meanwhile_stops_nothing() {
    let (_dir, paths, as_root) = laid_out("unopened-meanwhile");
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&paths, &heard);
    let at = paths.grants();
    assert!(std::fs::write(&at, BEFORE).is_ok());
    let given = |at: &Path| !as_root || chown(at, Some(OPERATOR.0), Some(OPERATOR.1)).is_ok();

    let (refused, given) = tokio::join!(super::super::refused(&ctx), async { given(&at) });

    assert!(given && refused.is_empty(), "{refused:?}");
}

/// A refusal stands where the doctor was not asked, or has nothing to do with it, and an answer
/// stands.
#[tokio::test]
async fn only_a_doctor_that_could_not_answer_is_told_for() {
    let (_dir, paths, as_root) = laid_out("unopened-told");
    let ctx = ctx(&paths, &Arc::new(Heard::default()));
    assert!(std::fs::write(paths.grants(), BEFORE).is_ok());
    let refused = || Err(Box::new(super::super::stopped(&[])));
    let other = || {
        Err(Box::new(
            crate::config::store::Failure::Vanished {
                path: paths.env_file(),
            }
            .problem(),
        ))
    };

    assert!(super::super::or_told(&ctx, false, refused()).await.is_err());
    for answered in [refused(), other()] {
        let told = super::super::or_told(&ctx, true, answered).await;
        assert_eq!(told.is_ok(), as_root, "{told:?}");
    }
    let answered = dispatch(Command::Glossary, &ctx).await;
    assert!(super::super::or_told(&ctx, true, answered).await.is_ok());

    assert!(std::fs::remove_file(paths.grants()).is_ok());
    for answered in [refused(), other()] {
        assert!(super::super::or_told(&ctx, true, answered).await.is_err());
    }
}
