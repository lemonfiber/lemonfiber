use super::{begun, flushed};
use crate::config::store::Failure;

/// What cannot be flushed to the disk is not taken for kept, naming where.
#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_flushed_is_named() {
    let at = lemonfiber_fixtures::scratch::Scratch::named("aside-unflushed").join("gone");

    let refused = flushed(&at);

    assert!(matches!(refused, Err(Failure::NotWritten { path, .. }) if path == at));
}

/// Something in the way of the directory an update keeps the version in refuses the update,
/// and is not followed.
#[cfg(unix)]
#[test]
fn an_update_whose_directory_cannot_be_made_does_not_begin() {
    let env_file = crate::test_support::env_at("aside-in-the-way", "a-password");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let root = super::root(&ctx).unwrap_or_default();
    assert!(std::fs::create_dir_all(&root).is_ok());
    let elsewhere = root.join("elsewhere");
    assert!(std::os::unix::fs::symlink(&elsewhere, root.join("komga.coming")).is_ok());

    let refused = begun(&ctx, "komga").err();

    assert_eq!(
        refused.map(|why| why.code.to_string()).as_deref(),
        Some("CONFIG-2")
    );
    assert!(!elsewhere.exists());
}
