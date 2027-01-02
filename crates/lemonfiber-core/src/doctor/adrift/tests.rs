use lemonfiber_fixtures::volumed::Volumed;
use lemonfiber_manifest::container::Mount;

use super::{AdriftCheck, CHECK};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::plugin::Register;

/// A machine with a plugin whose mount is marked where `is_marked`, and the volumes of
/// `volumes`.
fn machine(name: &str, is_marked: bool, volumes: std::sync::Arc<Volumed>) -> Ctx {
    let env = crate::test_support::env_without_password(name);
    let mut ctx = crate::test_support::a_context()
        .engine_volumes(volumes)
        .build();
    ctx.settings.env_file = Some(env.to_path_buf());
    let mut placed = crate::test_support::a_placed("books", &[], None);
    placed.fields.mount = vec![Mount {
        from: "library".to_owned(),
        to: "/library".to_owned(),
        ro: false,
        spared: is_marked,
        state: None,
        index: None,
    }];
    let mut register = Register::default();
    register.replace(crate::test_support::an_installed("books", vec![placed]));
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(at.as_deref(), &register).is_ok());
    crate::test_support::Holds::holding(ctx, env)
}

/// What a check of `ctx` finds.
async fn found(ctx: Ctx) -> Vec<Finding> {
    let check = AdriftCheck::new(ctx);
    assert_eq!(check.category(), Category::Storage);
    check.run().await
}

/// The note of the one finding, which is no fault.
fn note(found: &[Finding]) -> String {
    match found {
        [
            Finding {
                check,
                verdict: Verdict::Pass { note },
                ..
            },
        ] if check == CHECK => note.clone().unwrap_or_default(),
        other => format!("not one note: {other:?}"),
    }
}

#[tokio::test]
async fn volumes_no_container_has_are_counted_in_one_note_and_not_read() {
    let volumes = Volumed::holding(&[
        (Volumed::given(1).as_str(), &[("a.epub", "a book")]),
        (Volumed::given(2).as_str(), &[]),
    ]);

    let said = note(&found(machine("adrift-two", true, volumes.clone())).await);

    assert!(said.contains("there are 2"), "{said}");
    assert!(said.contains("may hold files"), "{said}");
    assert!(said.contains("did not look inside"), "{said}");
    assert!(volumes.handed_over().is_empty());
}

#[tokio::test]
async fn a_machine_without_such_volumes_is_said_to_have_none() {
    let found = found(machine("adrift-none", true, Volumed::none())).await;

    assert_eq!(note(&found), "there are none");
}

#[tokio::test]
async fn nothing_is_asked_where_no_plugin_marks_a_mount() {
    let volumes = Volumed::holding(&[(Volumed::given(1).as_str(), &[])]);

    assert!(
        found(machine("adrift-unmarked", false, volumes))
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn plugins_that_cannot_be_read_are_said_and_not_taken_for_none() {
    let ctx = machine("adrift-unread", true, Volumed::none());
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(at.is_some_and(|at| std::fs::write(at, "{").is_ok()));

    let found = found(ctx).await;

    assert!(
        matches!(
            found.as_slice(),
            [Finding {
                verdict: Verdict::Skipped { .. },
                ..
            }]
        ),
        "{found:?}"
    );
}

#[tokio::test]
async fn an_engine_that_does_not_say_is_no_fault() {
    let found = found(machine("adrift-silent", true, Volumed::silent())).await;

    assert!(
        matches!(
            found.as_slice(),
            [Finding {
                verdict: Verdict::Skipped { .. },
                ..
            }]
        ),
        "{found:?}"
    );
}
