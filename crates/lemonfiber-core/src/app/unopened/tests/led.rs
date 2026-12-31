//! What root, and whoever else, does over a record of root's in the operator's directory.

use std::os::unix::fs::{chown, MetadataExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;

use crate::app::command::Diagnosing;
use crate::app::{dispatch, Command, Ctx, Outcome};
use crate::companion::served::Served;
use crate::config::paths::Paths;
use crate::config::{store, Settings};
use crate::doctor::{Narrowing, Verdict};
use crate::error::codes::config::LEFT_BY_ROOT;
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
    for own in [paths.config_dir(), paths.data_dir(), &paths.companion()] {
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
                let said = stopped.remedies.first().and_then(|one| one.detail.clone());
                assert_eq!(said.as_deref(), Some("lemonfiber doctor"), "{record:?}");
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

/// The doctor answers with what gives a settings file of root's back, though nothing else can be
/// asked over it.
#[tokio::test]
async fn the_doctor_gives_back_a_settings_file_nothing_can_be_read_past() {
    let (_dir, paths, as_root) = laid_out("unopened-doctor");
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&paths, &heard);
    assert!(std::fs::write(paths.env_file(), "TZ=UTC\n").is_ok());

    let asked = Diagnosing {
        narrowing: Narrowing::Check("config.left-by-root".to_owned()),
        disruptive: false,
        accept: None,
    };
    let told =
        super::super::or_told(&ctx, as_root, dispatch(Command::Doctor(asked), &ctx).await).await;

    let Ok(Outcome::Doctor(report)) = told else {
        unreachable!("the doctor answers: {told:?}");
    };
    let commands: Vec<String> = report
        .findings
        .iter()
        .filter_map(|one| match &one.verdict {
            Verdict::Fail(problem) => {
                Some(problem.remedies.iter().filter_map(|one| one.detail.clone()))
            }
            _ => None,
        })
        .flatten()
        .collect();
    let gives = commands
        .iter()
        .any(|one| one.starts_with("sudo chown -h 1000:1001 ") && one.contains("/.env"));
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

/// A refusal of root's stands where the doctor has nothing to do with it, and an answer stands.
#[tokio::test]
async fn only_a_doctor_that_could_not_answer_is_told_for() {
    let (_dir, paths, _) = laid_out("unopened-told");
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&paths, &heard);
    let refused = || Err(Box::new(super::super::stopped(&[paths.grants()])));
    assert!(super::super::or_told(&ctx, false, refused()).await.is_err());
    assert!(matches!(
        super::super::or_told(&ctx, true, refused()).await,
        Ok(Outcome::Doctor(_))
    ));
}
