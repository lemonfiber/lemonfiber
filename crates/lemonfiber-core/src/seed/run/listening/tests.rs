//! What a pass is served while it runs, and what it says once it has ended.

use lemonfiber_fixtures::scratch::Scratch;

use super::{left, served};
use crate::config::Settings;
use crate::listener::{Drawing, tests::wanting};
use crate::seed::State;

/// A machine keeping its configuration under a directory of its own, whose stack holds
/// nothing that reaches the core.
fn machine(named: &str) -> crate::app::Ctx {
    let dir = Scratch::new(&format!("seed-listening-{named}"));
    crate::test_support::a_context()
        .settings(Settings {
            companion: Some(dir.to_path_buf()),
            env_file: Some(dir.join(".env")),
            ..Settings::default()
        })
        .holding(dir)
        .build()
}

#[tokio::test]
async fn a_pass_over_a_stack_that_needs_nothing_served_is_served_nothing_and_says_nothing() {
    let ctx = machine("unneeded");
    let served = served(&ctx, Drawing::Afresh).await;
    assert!(served.is_none());
    assert_eq!(left(&ctx, served).await, None);
}

#[tokio::test]
async fn a_pass_nothing_was_served_for_says_why() {
    let ctx = machine("unserved");
    let said = left(
        &ctx,
        Some(Err("another program holds port 20001".to_owned())),
    )
    .await;
    assert_eq!(
        said.map(|wiring| wiring.state),
        Some(State::Unmatched {
            reason: "another program holds port 20001".to_owned()
        })
    );
}

/// What a pass serves itself ends with it, and the pass says so with the command that keeps
/// it served.
#[tokio::test]
async fn a_pass_that_served_it_itself_says_nothing_serves_it_once_it_has_ended() {
    let ctx = wanting("seed-ended").await;
    let serving = crate::listener::served(&ctx).await;
    assert!(serving.is_ok());
    let said = left(&ctx, Some(serving)).await;
    assert!(
        matches!(
            said.as_ref().map(|wiring| &wiring.state),
            Some(State::Unmatched { reason })
                if reason.contains("lemonfiber hosting install metrics")
        ),
        "{said:?}"
    );
}
