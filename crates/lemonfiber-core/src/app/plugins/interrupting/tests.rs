use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::Reporting;

use super::{said, started_again};
use crate::ports::docker::{Health, Lifecycle};

/// A start that installs a part names what it starts again of what runs here, and on a first
/// setup, where nothing runs yet, it names nothing.
#[tokio::test]
async fn a_first_setup_starts_nothing_again_and_a_later_start_names_what_it_does() {
    let part = crate::test_support::an_installed(
        "more",
        vec![crate::test_support::a_placed("more", &[], Some(5055))],
    );
    let stack: Vec<String> = crate::test_support::a_context()
        .build()
        .stack
        .manifest()
        .map(|manifest| manifest.services.into_iter().map(|one| one.id).collect())
        .unwrap_or_default();
    let up: Vec<&str> = stack.iter().map(String::as_str).collect();
    let mut named = Vec::new();
    for engine in [
        Reporting::default(),
        Reporting::holding(&up, Lifecycle::Running, Health::Healthy),
    ] {
        let env = crate::test_support::env_without_password("starting-again");
        let settings = crate::config::Settings {
            env_file: Some(env.path().to_path_buf()),
            ..crate::config::Settings::default()
        };
        let ctx = crate::test_support::a_context()
            .engine(Arc::new(engine))
            .settings(settings)
            .build();
        named.push(started_again(&ctx, &stack, std::slice::from_ref(&part)).await);
    }

    assert_eq!(named.first(), Some(&Vec::new()), "nothing runs yet");
    assert!(
        named
            .last()
            .is_some_and(|again| !again.is_empty() && !again.contains(&"more".to_owned())),
        "{named:?}"
    );
}

/// Over a stack that cannot be read, nothing is named as started again.
#[tokio::test]
async fn over_a_stack_that_cannot_be_read_nothing_is_named() {
    let part = crate::test_support::an_installed(
        "more",
        vec![crate::test_support::a_placed("more", &[], Some(5055))],
    );
    let ctx = crate::test_support::a_context()
        .over(crate::stack::Source::External(std::path::Path::new(
            "/lemonfiber/no/such/stack",
        )))
        .build();

    let again = started_again(&ctx, &["door".to_owned()], std::slice::from_ref(&part)).await;

    assert!(again.is_empty(), "{again:?}");
}

/// What an act starts again is said with the plugin it is for, and nothing is said where it
/// starts none again.
#[tokio::test]
async fn what_an_act_starts_again_is_said_with_the_plugin_it_is_for() {
    let part = crate::test_support::an_installed("more", Vec::new());
    let narrator = Arc::new(Heard::default());
    let mut ctx = crate::test_support::a_context().build();
    ctx.narrator = narrator.clone();

    said(&ctx, &part, &[]).await;
    assert!(narrator.said().is_empty(), "{:?}", narrator.said());

    said(&ctx, &part, &["guard".to_owned(), "client".to_owned()]).await;
    assert_eq!(
        narrator.said(),
        ["putting more on starts guard, client again"]
    );
}
