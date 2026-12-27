use std::sync::Arc;

use lemonfiber_fixtures::support::{refused, spoke, Recording, Reporting};

use super::{parked, unparked};
use crate::app::Ctx;
use crate::ports::docker::{Health, Lifecycle};

/// A machine running a service of the stack and one the stack does not hold, whose engine
/// answers every command with `answer`.
fn machine(runner: &Arc<Recording>) -> Ctx {
    let mut ctx = crate::test_support::a_context().build();
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["caddy", "orphan"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx.seams.runner = Arc::clone(runner) as Arc<dyn crate::ports::process::Runner>;
    ctx
}

/// The words after the program of each command `runner` was given.
fn asked(runner: &Recording) -> Vec<Vec<String>> {
    runner
        .seen()
        .into_iter()
        .map(|argv| argv.into_iter().skip(1).collect())
        .collect()
}

/// Only what the project does not declare is stopped apart from it, and it is started again.
#[tokio::test]
async fn a_container_the_stack_does_not_hold_is_stopped_for_the_backup_and_started_again() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine(&runner);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };

    let held = parked(&ctx, &manifest).await;
    unparked(&ctx, &held).await;

    assert_eq!(held, vec!["id-orphan".to_owned()]);
    assert_eq!(
        asked(&runner),
        vec![
            vec!["stop".to_owned(), "id-orphan".to_owned()],
            vec!["start".to_owned(), "id-orphan".to_owned()]
        ]
    );
}

/// One the engine would not stop is not held as stopped, so it is not started either.
#[tokio::test]
async fn a_container_the_engine_would_not_stop_is_left_to_the_backup_to_refuse() {
    let runner = Arc::new(Recording::answering(Ok(refused("no"))));
    let ctx = machine(&runner);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };

    assert!(parked(&ctx, &manifest).await.is_empty());
    unparked(&ctx, &["id-orphan".to_owned()]).await;
    assert_eq!(asked(&runner).len(), 2);
}
