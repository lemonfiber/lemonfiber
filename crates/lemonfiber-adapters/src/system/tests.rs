use std::path::Path;

use super::{mounts_of, process, processes, Marked};

#[test]
fn this_process_is_listed_with_when_it_started_and_whose_it_is() {
    let own = process(std::process::id(), "NOTHING=has-this");
    assert!(
        own.as_ref()
            .is_some_and(|one| one.started > 0 && one.user.is_some()),
        "{own:?}"
    );
    assert_eq!(own.map(|one| one.marked), Some(Marked::Without));
    let all = processes("NOTHING=has-this").unwrap_or_default();
    assert!(all.len() > 1);
    assert!(all.iter().all(|one| one.marked != Marked::Carries));
}

#[test]
fn a_number_no_process_has_is_nobody() {
    assert_eq!(process(u32::MAX - 1, ""), None);
}

#[test]
fn the_mount_of_a_path_is_the_one_it_sits_on() {
    let here = std::env::temp_dir();
    let mounts = mounts_of(&here.canonicalize().unwrap_or(here));
    assert!(mounts.len() <= 1, "{mounts:?}");
    assert!(mounts_of(Path::new("nowhere at all")).is_empty());
}

#[test]
fn a_mark_is_carried_by_what_begins_with_it_and_an_empty_one_by_nothing() {
    use std::ffi::OsStr;
    assert!(super::begins(OsStr::new("MARK=7.ab"), "MARK=7."));
    assert!(!super::begins(OsStr::new("MARK=71.ab"), "MARK=7."));
    assert!(!super::begins(OsStr::new("MARK=7.ab"), ""));
}
