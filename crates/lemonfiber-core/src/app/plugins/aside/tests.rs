#[cfg(unix)]
use super::{begun, flushed};
#[cfg(unix)]
use crate::config::store::Failure;

/// What cannot be flushed to the disk is not taken for kept, naming where.
#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_flushed_is_named() {
    let at = lemonfiber_fixtures::scratch::Scratch::named("aside-unflushed").join("gone");

    let refused = flushed(&at);

    assert!(matches!(refused, Err(Failure::NotWritten { path, .. }) if path == at));
}

/// A secret a service takes from its environment is read whatever its files hold, and one of
/// another service is not.
#[test]
fn a_secret_in_a_services_environment_is_read_by_it() {
    let mut reader = crate::test_support::a_crossing_reader();
    let nowhere = std::path::Path::new("nowhere");
    let read = |reader: &crate::plugin::Installed| {
        let secrets = reader.declared.secrets.iter();
        secrets
            .filter(|one| super::returning::reads(reader, one, nowhere))
            .count()
    };
    assert_eq!(read(&reader), 0);

    for secret in &mut reader.declared.secrets {
        "reader".clone_into(&mut secret.of);
    }
    assert_eq!(read(&reader), 1);
}

/// Where the directory an update keeps the version in cannot be made the update is refused,
/// and a link in its place is taken away rather than followed.
#[cfg(unix)]
#[test]
fn an_update_whose_directory_cannot_be_made_does_not_begin() {
    use std::os::unix::fs::PermissionsExt as _;

    let env_file = crate::test_support::env_at("aside-in-the-way", "a-password");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let root = super::root(&ctx).unwrap_or_default();
    assert!(std::fs::create_dir_all(&root).is_ok());
    let mode = |mode| std::fs::set_permissions(&root, std::fs::Permissions::from_mode(mode));
    assert!(mode(0o500).is_ok());

    let refused = begun(&ctx, "komga").err();

    assert_eq!(
        refused.map(|why| why.code.to_string()).as_deref(),
        Some("CONFIG-2")
    );

    assert!(mode(0o700).is_ok());
    let (elsewhere, coming) = (root.join("elsewhere"), root.join("komga.coming"));
    assert!(std::fs::create_dir_all(&elsewhere).is_ok());
    assert!(std::fs::write(elsewhere.join("mine"), "kept").is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, &coming).is_ok());

    assert!(begun(&ctx, "komga").is_ok());

    assert!(!coming.is_symlink() && coming.is_dir());
    assert!(elsewhere.join("mine").exists());
}

/// A version is kept with an archive of what its service holds, or with none where it holds
/// nothing, and the update is refused where that archive cannot be written.
#[tokio::test]
async fn what_a_service_holds_is_copied_or_the_update_is_refused() {
    use std::sync::Arc;

    use crate::app::fixtures::{keeping_apart, FakeArchive};
    use lemonfiber_fixtures::handing::Handing;

    let scratch = lemonfiber_fixtures::scratch::Scratch::named("aside-copied");
    let stack = scratch.path().join("stack");
    let database = stack.join("config/komga/database.sqlite");
    assert!(std::fs::create_dir_all(stack.join("config/komga")).is_ok());
    assert!(std::fs::write(&database, "rows").is_ok());
    assert!(std::fs::write(scratch.path().join("a-file"), "").is_ok());
    let machine = |vault: FakeArchive| {
        let ctx = crate::test_support::a_context().trees(Handing::willing());
        keeping_apart(ctx.build(), &Arc::new(vault))
    };
    let (held, without) = ("komga", "comics");
    let placed = |name: &str| crate::test_support::a_placed(name, &[], None);
    let ctx = machine(FakeArchive::roomy());
    let into = scratch.path().join("kept.tar.gz");

    let nothing = super::state::out(&ctx, &stack, &placed(without), &into).await;
    assert_eq!(nothing.ok(), Some(Vec::new()));
    assert!(!into.exists());

    let copied = super::state::out(&ctx, &stack, &placed(held), &into).await;
    assert_eq!(copied.ok(), Some(vec!["config".to_owned()]));

    let beneath_a_file = scratch.path().join("a-file/kept.tar.gz");
    for taken in [&into, &beneath_a_file] {
        let refused = super::state::out(&ctx, &stack, &placed(held), taken).await;
        assert!(refused.is_err(), "{}", taken.display());
    }

    let unmeasured = machine(FakeArchive {
        space: Err(crate::archive::Fault::new("no such volume")),
        ..FakeArchive::roomy()
    });
    let another = scratch.path().join("another.tar.gz");
    let refused = super::state::out(&unmeasured, &stack, &placed(held), &another).await;
    assert!(refused.is_err());
}

/// Two things moved out of the way in one second go by names of their own.
#[test]
fn what_is_moved_out_of_the_way_never_takes_a_name_in_use() {
    let env_file = crate::test_support::env_at("aside-left", "a-password");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let first = super::left_for(&ctx, "komga").unwrap_or_default();
    assert!(std::fs::create_dir_all(&first).is_ok());

    let second = super::left_for(&ctx, "komga").unwrap_or_default();

    assert!(first != second && first.parent() == second.parent());
}

/// A service is taken back from the stack only where the version coming back stands in its place,
/// its data comes back and the version on has none of it.
#[test]
fn a_service_the_version_on_still_has_is_not_taken_back() {
    use crate::test_support::{a_placed, an_installed};

    let mut placed = a_placed("komga", &[], None);
    placed.replaces = Some("komga".to_owned());
    let was = an_installed("komga", vec![placed]);
    let aside = super::Aside {
        stamp: crate::instant::Instant::from_seconds(1),
        was: was.clone(),
        to: was.clone(),
        claimed: Vec::new(),
        credentials: std::collections::BTreeMap::new(),
        state: std::iter::once(("komga".to_owned(), Vec::new())).collect(),
        withdrawn: Vec::new(),
        shut: Vec::new(),
    };
    let returning = super::Returning {
        aside: &aside,
        at: std::path::Path::new("nowhere"),
    };
    let another = an_installed("komga", vec![a_placed("another", &[], None)]);

    assert_eq!(super::taken_back(&another, &returning), ["komga"]);
    assert!(super::taken_back(&was, &returning).is_empty());
}
