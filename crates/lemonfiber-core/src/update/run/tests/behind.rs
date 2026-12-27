//! A confirmed update with no service to move and a plugin to bring along: the stack is
//! stopped, captured and started again before the plugin is touched.

use std::sync::Arc;

use lemonfiber_fixtures::staged::{Coming, Machine};

use super::*;
use crate::app::fixtures::FakeArchive;
use crate::plugin::Installed;
use crate::test_support::adapted::parts_recorded;
use crate::test_support::{a_context, a_password, aged, env_at};

/// The plugin that is behind.
const PART: &str = "seerr";

/// A machine with every part installed, [`PART`] at an earlier release's copy and as
/// `change` makes it, whose engine and runner are `machine` and whose backups `archive`
/// takes.
fn behind(
    name: &str,
    (machine, archive): (&Arc<Machine>, &Arc<FakeArchive>),
    change: impl Fn(&mut Installed),
) -> Ctx {
    let env_file = env_at(name, &a_password());
    let kept = env_file.with_file_name("kept");
    let stack = env_file.with_file_name("data").join("stack");
    let mut ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build()
        .with_archives(crate::archive::Archiving {
            paths: crate::config::paths::Paths::rooted(&kept, &kept),
            vault: Arc::clone(archive) as Arc<dyn crate::archive::Vault>,
        })
        .with_images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .with_patience(std::time::Duration::ZERO);
    ctx.seams.engine = Arc::clone(machine) as Arc<dyn crate::ports::docker::Engine>;
    ctx.seams.runner = Arc::clone(machine) as Arc<dyn crate::ports::process::Runner>;
    parts_recorded(&ctx);
    aged(&ctx, PART, change);
    ctx
}

/// A confirmed update of [`PART`] alone.
fn confirmed() -> Asked {
    Asked {
        service: Some(PART.to_owned()),
        confirm: true,
        ..asking()
    }
}

/// Whether one of the commands `machine` was asked for holds the word `word`.
fn ran(machine: &Machine, word: &str) -> bool {
    machine
        .asked()
        .iter()
        .any(|argv| argv.iter().any(|one| one == word))
}

/// Whether `machine` was asked to fetch an image before the stack was stopped, as an update
/// with a service to move asks it.
fn fetched_before_the_stop(machine: &Machine) -> bool {
    machine
        .asked()
        .iter()
        .take_while(|argv| argv.iter().all(|word| word != "stop"))
        .any(|argv| argv.iter().any(|word| word == "pull"))
}

#[tokio::test]
async fn a_plugin_is_brought_along_only_once_the_stack_is_backed_up() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind", (&machine, &archive), |_| ());

    let report = Box::pin(update(&ctx, confirmed())).await;

    assert_eq!(archive.writes().len(), 1, "{report:?}");
    assert!(ran(&machine, "stop"));
    assert!(!fetched_before_the_stop(&machine), "{:?}", machine.asked());
    let Ok(report) = report else {
        unreachable!("the update answers: {report:?}")
    };
    assert!(report.backup.is_some());
    assert!(report.changes.is_empty());
    assert_eq!(
        report
            .moved
            .iter()
            .map(|one| (one.plugin.as_str(), one.from.is_some()))
            .collect::<Vec<_>>(),
        vec![(PART, true)]
    );
}

#[tokio::test]
async fn a_plugin_that_would_not_be_updated_stops_and_backs_up_nothing() {
    let machine = Machine::coming(Coming::Answering);
    let archive = Arc::new(FakeArchive::roomy());
    let ctx = behind("update-behind-refused", (&machine, &archive), |one| {
        for placed in &mut one.services {
            "999.0.0".clone_into(&mut placed.tag);
        }
    });

    let report = Box::pin(update(&ctx, confirmed())).await;

    assert!(archive.writes().is_empty());
    assert!(!ran(&machine, "stop"));
    assert!(
        report.as_ref().is_ok_and(
            |report| matches!(report.moved.as_slice(), [one] if !one.taken && one.why.is_some())
                && report.moves.iter().any(|one| one.plugin == PART)
        ),
        "{report:?}"
    );
}
