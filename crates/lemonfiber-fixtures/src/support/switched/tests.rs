use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use lemonfiber_ports::docker::{Engine, Health, Lifecycle, LogQuery};

use super::Switched;
use crate::support::Reporting;

/// The engine before the switch.
fn before() -> Reporting {
    Reporting::absent()
}

/// The engine after it.
fn after() -> Reporting {
    Reporting::holding(&["radarr"], Lifecycle::Running, Health::Healthy)
        .saying("radarr", "started")
        .saying_rootless(true)
}

/// Whether each answer of `engine` came back, in the order list, exec, stats, logs, and
/// whether it says it is rootless.
async fn answered(engine: &dyn Engine) -> [bool; 5] {
    let query = LogQuery {
        tail: LogQuery::BEGIN_WITH,
        follow: false,
    };
    [
        engine.list("lemonfiber").await.is_ok(),
        engine.exec("radarr", &["true".to_owned()]).await.is_ok(),
        engine.stats("lemonfiber").await.is_ok(),
        engine
            .logs("lemonfiber", &["radarr".to_owned()], query)
            .await
            .is_ok(),
        engine.rootless().await.ok().flatten().is_some(),
    ]
}

#[tokio::test]
async fn it_answers_as_the_engine_before_until_the_switch_and_as_the_one_after_from_then_on() {
    let flipped = Arc::new(AtomicBool::new(false));
    let seen = flipped.clone();
    let engine = Switched {
        before: Arc::new(before()),
        after: Arc::new(after()),
        switched: Box::new(move || seen.load(Ordering::SeqCst)),
    };
    let (was, will) = (answered(&before()).await, answered(&after()).await);
    assert_ne!(was, will, "the two engines answer apart");

    let first = answered(&engine).await;
    flipped.store(true, Ordering::SeqCst);
    let then = answered(&engine).await;

    assert_eq!(first, was);
    assert_eq!(then, will);
}
