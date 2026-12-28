//! One entry of an archive put in its place.

use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::Path;

use lemonfiber_fixtures::scratch::Scratch;

use super::scratch;
use crate::archive::unpack::put;

/// An empty directory of the test's own.
fn made(name: &str) -> Scratch {
    let dir = scratch(name);
    assert!(std::fs::create_dir_all(dir.path()).is_ok());
    dir
}

/// An archive of one file, `contents`, anybody's to read and changed at `changed`.
fn holding(contents: &[u8], changed: u64) -> Vec<u8> {
    let mut header = tar::Header::new_gnu();
    header.set_size(contents.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(changed);
    let mut builder = tar::Builder::new(Vec::new());
    let added = builder.append_data(&mut header, "file", contents);
    assert!(added.is_ok());
    builder.into_inner().unwrap_or_default()
}

/// What putting the one entry of `archive` at `at` came to.
fn placed(archive: &[u8], at: &Path) -> bool {
    let mut archive = tar::Archive::new(archive);
    let entries = archive.entries().into_iter().flatten().flatten();
    entries
        .map(|mut entry| put(&mut entry, at).is_ok())
        .eq([true])
}

#[test]
fn a_link_in_the_way_of_an_entry_is_replaced_and_what_it_points_at_left() {
    let dir = made("placed-link");
    let (outside, at) = (dir.join("outside"), dir.join("file"));
    assert!(std::fs::write(&outside, "theirs").is_ok());
    assert!(symlink(&outside, &at).is_ok());

    assert!(placed(&holding(b"restored", 1_000), &at));

    assert_eq!(
        std::fs::read(&outside).ok().as_deref(),
        Some(b"theirs".as_slice())
    );
    assert_eq!(
        std::fs::read(&at).ok().as_deref(),
        Some(b"restored".as_slice())
    );
    let found = std::fs::symlink_metadata(&at);
    assert!(found.is_ok_and(|found| found.is_file()
        && found.permissions().mode() & 0o777 == 0o600
        && found.modified().is_ok_and(|at| at
            .duration_since(std::time::UNIX_EPOCH)
            .is_ok_and(|at| at.as_secs() == 1_000))));
}

#[test]
fn an_entry_changed_at_a_time_no_machine_holds_is_put_all_the_same() {
    let dir = made("placed-time");
    let at = dir.join("file");

    assert!(placed(&holding(b"restored", u64::MAX), &at));

    assert_eq!(
        std::fs::read(&at).ok().as_deref(),
        Some(b"restored".as_slice())
    );
}
