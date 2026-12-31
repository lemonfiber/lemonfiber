//! Where the paths a service says it rebuilds may lie.

use super::super::Mount;
use super::{plain, wrong, NONE};

#[test]
fn what_a_service_rebuilds_lies_beneath_its_configuration_directory() {
    let none = NONE;
    let paths = [
        "cache".to_owned(),
        "../etc".to_owned(),
        "/var/log".to_owned(),
        "${LOGS}".to_owned(),
    ];
    let mut rebuilding = plain(&none);
    rebuilding.rebuilt = &paths;
    let found = wrong(&rebuilding);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found
        .iter()
        .all(|one| one.ends_with("beneath its configuration directory or a mount of its own")));
    assert!(!found.iter().any(|one| one.contains("rebuilt cache:")));
}

/// A path beneath a mount of the service's own is one it may rebuild, and none is beneath a mount
/// that lands in the data location or that it only reads.
#[test]
fn what_a_service_rebuilds_lies_beneath_no_mount_but_one_it_alone_writes() {
    let none = NONE;
    let mount = |from: &str, to: &str, ro: bool| Mount {
        from: from.to_owned(),
        to: to.to_owned(),
        ro,
    };
    let mounts = [
        mount("state", "/state", false),
        mount("library", "/data/media", false),
        mount("theirs", "/theirs", true),
    ];
    let paths = [
        "state/guard.json",
        "library/index",
        "theirs/list",
        "stateless",
    ]
    .map(str::to_owned);
    let mut rebuilding = plain(&none);
    rebuilding.takes_data = true;
    rebuilding.mounts = &mounts;
    rebuilding.rebuilt = &paths;

    let found = wrong(&rebuilding);

    let refused = |path: &str| {
        found
            .iter()
            .any(|one| one.contains(&format!("rebuilt {path}")))
    };
    assert!(!refused("state/guard.json"), "{found:?}");
    assert!(refused("library/index"), "{found:?}");
    assert!(refused("theirs/list"), "{found:?}");
    assert!(!refused("stateless"), "{found:?}");
}
