use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::hosting::Hosting;

use super::{renewed, standing_on, Outdated, Renewed};
use crate::app::Ctx;
use crate::ports::hosting::{Held, Manager, Standing};
use crate::ports::Host;

fn machine(manager: Arc<Hosting>) -> Ctx {
    crate::test_support::a_context()
        .build()
        .with_hosting(manager as Arc<dyn Host>)
}

/// The guard, running for two forms.
fn a_guard() -> Held {
    Held {
        arguments: ["watch", "library", "books"].map(str::to_owned).to_vec(),
        ..Hosting::installed("watch", Standing::Running)
    }
}

#[tokio::test]
async fn what_runs_is_started_again_exactly_as_it_is_installed() {
    let manager = Hosting::holding(Manager::Launchd, "watch", a_guard());

    let came = renewed(&machine(Arc::clone(&manager))).await;

    assert_eq!(came.restarted, ["watch"]);
    assert_eq!(came.outdated, Vec::<Outdated>::new());
    let placed = manager.placed();
    let [again] = placed.as_slice() else {
        unreachable!("one command runs: {placed:?}")
    };
    assert_eq!(again.arguments, ["watch", "library", "books"]);
    assert_eq!(again.program, PathBuf::from("/usr/local/bin/lemonfiber"));
    assert_eq!(again.output, PathBuf::from("/records/watch.log"));
}

/// What does not run is not started by a restore, and the start at login is over once it is
/// done.
#[tokio::test]
async fn what_does_not_run_or_runs_once_is_left_as_it_is() {
    for (name, standing) in [("metrics", Standing::Stopped), ("boot", Standing::Running)] {
        let held = Hosting::installed(name, standing);
        let manager = Hosting::holding(Manager::Launchd, name, held);
        let ctx = machine(Arc::clone(&manager));

        assert_eq!(renewed(&ctx).await, Renewed::default(), "{name}");
        assert_eq!(standing_on(&ctx).await, Vec::<Outdated>::new(), "{name}");
        assert!(manager.placed().is_empty(), "{name}");
    }
    let nowhere = machine(Hosting::unsupported());
    assert_eq!(renewed(&nowhere).await, Renewed::default());
}

#[tokio::test]
async fn what_could_not_be_started_again_is_named_with_its_command() {
    let manager = Hosting::holding(Manager::Launchd, "watch", a_guard());
    manager.refuse_next("it is busy", a_guard());
    let refused = renewed(&machine(manager)).await;
    let unnamed = Held {
        program: None,
        ..a_guard()
    };
    let unsaid = renewed(&machine(Hosting::holding(
        Manager::Launchd,
        "watch",
        unnamed,
    )))
    .await;

    for (came, says_why) in [(refused, true), (unsaid, false)] {
        assert_eq!(came.restarted, Vec::<String>::new());
        let [one] = came.outdated.as_slice() else {
            unreachable!("one command goes on as it was: {came:?}")
        };
        assert_eq!(one.command, "lemonfiber hosting install watch");
        assert_eq!(one.why.is_some(), says_why, "{one:?}");
    }
}

#[tokio::test]
async fn what_runs_can_be_named_without_starting_it_again() {
    let manager = Hosting::holding(Manager::Launchd, "watch", a_guard());

    let named = standing_on(&machine(Arc::clone(&manager))).await;

    assert!(matches!(named.as_slice(), [one] if one.name == "watch"));
    assert!(manager.placed().is_empty());
}
