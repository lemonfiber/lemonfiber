use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::scratch::Scratch;

use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::config::{Surroundings, DATA_ROOT_KEY, OFFLINE_KEY};
use crate::test_support::a_context;

/// A run started on a machine nobody has set up, and where it keeps its files.
fn unset(named: &str) -> (Scratch, Paths, Ctx) {
    let scratch = Scratch::named(&format!("afresh-{named}"));
    let dir = scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let _ = std::fs::create_dir_all(paths.config_dir());
    let ctx = a_context().build().surrounded_by(Surroundings {
        paths: Some(paths.clone()),
        ..Surroundings::default()
    });
    (scratch, paths, ctx)
}

/// Write `line` as the whole of the environment file beneath `paths`.
fn written(paths: &Paths, line: &str) {
    assert!(std::fs::write(paths.env_file(), format!("{line}\n")).is_ok());
}

#[tokio::test]
async fn a_command_reads_what_was_written_since_the_run_started() {
    let (_held, paths, ctx) = unset("written");
    assert_eq!(ctx.as_it_stands(false).await.settings.data_root, None);

    written(&paths, &format!("{DATA_ROOT_KEY}=/srv/media"));

    assert_eq!(
        ctx.as_it_stands(true).await.settings.data_root,
        Some(PathBuf::from("/srv/media"))
    );
    assert_eq!(ctx.settings.data_root, None, "the run itself is unchanged");
}

#[tokio::test]
async fn a_credential_is_proved_over_what_may_be_reached_now() {
    let (_held, paths, ctx) = unset("reaching");
    let before = ctx.as_it_stands(false).await;
    assert!(Arc::ptr_eq(&before.validator, &ctx.validator));

    written(&paths, &format!("{OFFLINE_KEY}=true"));

    let after = ctx.as_it_stands(false).await;
    assert_ne!(after.settings.reaching, ctx.settings.reaching);
    assert!(!Arc::ptr_eq(&after.validator, &ctx.validator));
}

#[tokio::test]
async fn a_context_told_of_no_place_to_read_them_keeps_the_settings_it_holds() {
    let mut ctx = a_context().build();
    ctx.settings.data_root = Some(PathBuf::from("/srv/held"));

    assert_eq!(
        ctx.as_it_stands(true).await.settings.data_root,
        Some(PathBuf::from("/srv/held"))
    );
}
