use std::sync::Arc;

use lemonfiber_fixtures::support::{Recording, Reporting, a_password, spoke};

use super::super::super::super::aside::{Aside, Returning};
use super::given_up;
use crate::instant::Instant;
use crate::test_support::{a_context, a_placed, an_installed, env_at};

/// A service of the stack's own that nobody can tell runs or not is stopped before its data is
/// written over.
#[tokio::test]
async fn a_service_nobody_can_tell_runs_is_stopped_too() {
    let env_file = env_at("giving-up-untold", &a_password());
    let stack = env_file.with_file_name("data").join("stack");
    let mut ctx = a_context()
        .engine(Arc::new(Reporting::absent()))
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack.clone()),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();
    let mut placed = a_placed("kiosk", &[], None);
    placed.replaces = Some("kiosk".to_owned());
    let was = an_installed("kiosk", vec![placed]);
    let now = an_installed("kiosk", Vec::new());
    let aside = Aside {
        stamp: Instant::from_seconds(1),
        was,
        to: now.clone(),
        claimed: Vec::new(),
        credentials: std::collections::BTreeMap::new(),
        state: std::iter::once(("kiosk".to_owned(), Vec::new())).collect(),
        bytes: std::collections::BTreeMap::new(),
        withdrawn: Vec::new(),
        shut: Vec::new(),
    };
    let returning = Returning {
        aside: &aside,
        at: std::path::Path::new("nowhere"),
    };

    let up = given_up(&ctx, &stack, (&now, Some(&returning))).await;

    assert!(up.is_ok_and(|up| up.taken == ["kiosk"] && up.ran == ["kiosk"]));
    assert!(
        runner
            .seen()
            .iter()
            .any(|argv| argv.iter().any(|one| one == "stop")
                && argv.iter().any(|one| one == "kiosk"))
    );
}
