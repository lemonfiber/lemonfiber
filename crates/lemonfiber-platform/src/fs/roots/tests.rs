use std::path::{Path, PathBuf};

use super::{left_by_root, Left};
use crate::fs::{shared_directory, write_shared, Owned, OWNER_FILE};
use crate::scratch::Scratch;

/// Root for a file of four bytes and for a directory nobody may write in, nobody known for a
/// link, and somebody else for the rest.
fn marked(meta: &std::fs::Metadata) -> Option<Owned> {
    let root = if meta.is_dir() {
        meta.permissions().readonly()
    } else {
        meta.len() == 4
    };
    (!meta.is_symlink()).then_some(Owned {
        uid: if root { 0 } else { 1000 },
        gid: if root { 0 } else { 1001 },
        mode: OWNER_FILE,
    })
}

/// Each file of `files` beneath `root`, with its directories, holding what is beside it.
fn made(root: &Path, files: &[(&str, &str)]) {
    for (at, held) in files {
        let at = root.join(at);
        assert!(shared_directory(at.parent().unwrap_or(root)).is_ok());
        assert!(write_shared(&at, held.as_bytes()).is_ok());
    }
}

/// Make each directory of `named` beneath `root` root's, or no longer.
#[cfg(unix)]
fn roots(root: &Path, named: &[&str], now: bool) {
    for one in named {
        let at = root.join(one);
        let Ok(meta) = std::fs::metadata(&at) else {
            unreachable!("the directory this test made is there");
        };
        let mut permissions = meta.permissions();
        permissions.set_readonly(now);
        assert!(std::fs::set_permissions(&at, permissions).is_ok());
    }
}

/// Where each of `found` stands beneath `root`, and whether it is given back whole.
fn told(found: &[Left], root: &Path) -> Vec<(PathBuf, bool)> {
    found
        .iter()
        .map(|one| {
            let at = one.at.strip_prefix(root).unwrap_or(&one.at);
            (at.to_path_buf(), one.whole)
        })
        .collect()
}

#[test]
fn what_root_left_in_a_directory_of_somebody_elses_is_found_and_nothing_apart_is() {
    let dir = Scratch::new("left");
    let root = dir.path().join("config");
    made(
        &root,
        &[
            ("settings", "root"),
            ("theirs", "theirs"),
            ("deeper/key", "root"),
            ("stack/service", "root"),
        ],
    );

    let found = left_by_root(&root, &[root.join("stack")], marked);

    assert_eq!(
        told(&found, &root),
        [("deeper/key".into(), false), ("settings".into(), false)]
    );
    assert!(found
        .iter()
        .all(|one| (one.to.uid, one.to.gid) == (1000, 1001)));
    let alone = left_by_root(&root.join("settings"), &[], marked);
    assert_eq!(alone.len(), 1);
    assert!(left_by_root(&root.join("none"), &[], marked).is_empty());
}

/// A directory of root's that holds something apart, or something of somebody else's, is
/// named by itself, and beside it only what is root's; one that holds root's alone is named
/// once for everything in it.
#[cfg(unix)]
#[test]
fn a_directory_of_roots_is_never_given_back_with_what_is_not_roots_in_it() {
    let dir = Scratch::new("left-whole");
    let home = dir.path().join("home");
    made(
        &home,
        &[
            ("stack/config/player/library", "root"),
            ("stack/compose", "root"),
            ("stack/own/one", "root"),
            ("stack/own/deep/two", "root"),
            ("stack/mixed/media", "a film of theirs"),
            ("stack/mixed/three", "root"),
        ],
    );
    let theirs = ["stack/own/deep", "stack/own", "stack/mixed", "stack"];
    roots(&home, &theirs, true);

    let found = left_by_root(&home, &[home.join("stack/config")], marked);

    roots(&home, &theirs, false);
    assert_eq!(
        told(&found, &home),
        [
            ("stack".into(), false),
            ("stack/compose".into(), false),
            ("stack/mixed".into(), false),
            ("stack/mixed/three".into(), false),
            ("stack/own".into(), true),
        ]
    );
}
