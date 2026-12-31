use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::scratch::Scratch;

use super::super::copied::{service, Weighed};
use super::AccessLists;
use crate::backup::{Item, Served};
use crate::held::entries::Measured;

/// The service `name`, whose configuration lies at `at` without its `cache`.
fn weighed(name: &str, at: &Path) -> Weighed {
    let served = Served {
        name: name.to_owned(),
        directories: vec![Item {
            source: at.to_path_buf(),
            archive_path: format!("services/{name}"),
            label: name.to_owned(),
            left_out: vec![PathBuf::from("cache")],
        }],
    };
    Weighed {
        service: service("lemonfiber", &served, None),
        served,
        measured: Arc::new(Measured::default()),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn each_file_with_an_access_list_is_named_and_each_directory_that_is_shut_once() {
    use std::os::unix::fs::PermissionsExt as _;

    use lemonfiber_platform::listed;

    let scratch = Scratch::new("access-lists");
    let (open, shut) = (scratch.path().join("open"), scratch.path().join("shut"));
    let within = shut.join("theirs");
    for made in [&open.join("cache"), &within] {
        assert!(std::fs::create_dir_all(made).is_ok());
    }
    for (file, is_listed) in [("a", true), ("b", false), ("cache/c", true)] {
        assert!(std::fs::write(open.join(file), "rows").is_ok());
        assert!(
            !is_listed || listed::give(&open.join(file)).is_ok(),
            "{file}"
        );
    }
    let mode = |mode| std::fs::set_permissions(&within, std::fs::Permissions::from_mode(mode));
    assert!(mode(0o000).is_ok());

    let lists = AccessLists::of(&[weighed("open", &open), weighed("shut", &shut)]);

    assert!(mode(0o700).is_ok());
    assert!(lists.looked);
    let found: Vec<_> = lists
        .found
        .iter()
        .map(|one| (one.service.as_str(), one.paths.clone()))
        .collect();
    assert_eq!(found, [("open", vec![PathBuf::from("services/open/a")])]);
    assert_eq!(lists.unseen, ["shut"]);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn a_platform_that_says_nothing_of_access_lists_is_said_not_to_have_looked() {
    let scratch = Scratch::new("access-lists");

    let lists = AccessLists::of(&[weighed("open", scratch.path())]);

    assert_eq!(lists, AccessLists::default());
    assert!(!lists.looked);
}
