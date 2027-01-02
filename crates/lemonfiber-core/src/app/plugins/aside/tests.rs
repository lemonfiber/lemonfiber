use lemonfiber_fixtures::support::a_password;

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

    let env_file = crate::test_support::env_at("aside-in-the-way", &a_password());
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

    let refused = begun(&ctx, "kiosk").err();

    assert_eq!(
        refused.map(|why| why.code.to_string()).as_deref(),
        Some("CONFIG-2")
    );

    assert!(mode(0o700).is_ok());
    let (elsewhere, coming) = (root.join("elsewhere"), root.join("kiosk.coming"));
    assert!(std::fs::create_dir_all(&elsewhere).is_ok());
    assert!(std::fs::write(elsewhere.join("mine"), "kept").is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, &coming).is_ok());

    assert!(begun(&ctx, "kiosk").is_ok());

    assert!(!coming.is_symlink() && coming.is_dir());
    assert!(elsewhere.join("mine").exists());
}

/// Two things moved out of the way in one second go by names of their own.
#[test]
fn what_is_moved_out_of_the_way_never_takes_a_name_in_use() {
    let env_file = crate::test_support::env_at("aside-left", &a_password());
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let first = super::left_for(&ctx, "kiosk").unwrap_or_default();
    assert!(std::fs::create_dir_all(&first).is_ok());

    let second = super::left_for(&ctx, "kiosk").unwrap_or_default();

    assert!(first != second && first.parent() == second.parent());
}

/// A service is taken back from the stack only where the version coming back stands in its place,
/// its data comes back and the version on has none of it.
#[test]
fn a_service_the_version_on_still_has_is_not_taken_back() {
    use crate::test_support::{a_placed, an_installed};

    let mut placed = a_placed("kiosk", &[], None);
    placed.replaces = Some("kiosk".to_owned());
    let was = an_installed("kiosk", vec![placed]);
    let aside = super::Aside {
        stamp: crate::instant::Instant::from_seconds(1),
        was: was.clone(),
        to: was.clone(),
        claimed: Vec::new(),
        credentials: std::collections::BTreeMap::new(),
        state: std::iter::once(("kiosk".to_owned(), Vec::new())).collect(),
        bytes: std::collections::BTreeMap::new(),
        withdrawn: Vec::new(),
        shut: Vec::new(),
    };
    let returning = super::Returning {
        aside: &aside,
        at: std::path::Path::new("nowhere"),
    };
    let another = an_installed("kiosk", vec![a_placed("another", &[], None)]);

    assert_eq!(super::taken_back(&another, &returning), ["kiosk"]);
    assert!(super::taken_back(&was, &returning).is_empty());
}

/// Where a service that is no adapter moves or goes, what every service of its plugin keeps is
/// kept, a database on the same image among them; an adapter that moves alone brings nothing
/// of the others along.
#[test]
fn what_a_plugin_keeps_is_kept_together_but_for_an_adapter_alone() {
    let mut adapter = crate::test_support::a_placed("tracker-adapter", &[], None);
    adapter.fronts = Some("tracker".to_owned());
    let services = vec![
        crate::test_support::a_placed("tracker", &[], None),
        crate::test_support::a_placed("database", &[], None),
        adapter,
    ];
    let was = crate::test_support::an_installed("tracker", services);
    let moving = |service: &str| {
        let mut to = was.clone();
        for one in to.services.iter_mut().filter(|one| one.service == service) {
            "sha256:another".clone_into(&mut one.digest);
        }
        to
    };
    let named = |to: &crate::plugin::Installed| -> Vec<String> {
        let moved = super::moved(&was, to);
        moved.iter().map(|one| one.service.clone()).collect()
    };
    let every = ["tracker", "database", "tracker-adapter"];

    assert!(named(&was).is_empty());
    assert_eq!(named(&moving("tracker-adapter")), ["tracker-adapter"]);
    assert_eq!(named(&moving("tracker")), every);
    assert_eq!(named(&moving("database")), every);

    let mut without = was.clone();
    without.services.retain(|one| one.service != "tracker");
    assert_eq!(named(&without), every);
}
