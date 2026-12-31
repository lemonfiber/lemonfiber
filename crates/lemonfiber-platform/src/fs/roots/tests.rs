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

/// Where `dir` is, no link on the way to it.
fn real(dir: &Scratch) -> PathBuf {
    std::fs::canonicalize(dir.path()).unwrap_or_default()
}

/// Where each of `found` that is beneath `root` stands there, and whether it is given back whole.
fn told(found: &[Left], root: &Path) -> Vec<(PathBuf, bool)> {
    found
        .iter()
        .filter(|one| one.at.starts_with(root))
        .map(|one| {
            let at = one.at.strip_prefix(root).unwrap_or(&one.at);
            (at.to_path_buf(), one.whole)
        })
        .collect()
}

#[test]
fn what_root_left_in_a_directory_of_somebody_elses_is_found_and_nothing_apart_is() {
    let dir = Scratch::new("left");
    let root = real(&dir).join("config");
    made(
        &root,
        &[
            ("settings", "root"),
            ("theirs", "theirs"),
            ("deeper/key", "root"),
            ("stack/service", "root"),
        ],
    );

    let found = left_by_root(&root, &[root.join("stack")], marked).left;

    assert_eq!(
        told(&found, &root),
        [("deeper/key".into(), false), ("settings".into(), false)]
    );
    assert!(found
        .iter()
        .all(|one| (one.to.uid, one.to.gid) == (1000, 1001)));
    let alone = left_by_root(&root.join("settings"), &[], marked).left;
    assert_eq!(told(&alone, &root).len(), 1);
    let none = left_by_root(&root.join("none"), &[], marked);
    assert!(none.left.iter().all(|one| !one.at.starts_with(&root)));
    assert!(none.unread.is_empty());
}

/// A directory of root's that holds something apart, or something of somebody else's, is
/// named by itself, and beside it only what is root's; one that holds root's alone is named
/// once for everything in it.
#[cfg(unix)]
#[test]
fn a_directory_of_roots_is_never_given_back_with_what_is_not_roots_in_it() {
    let dir = Scratch::new("left-whole");
    let home = real(&dir).join("home");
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

    let found = left_by_root(&home, &[home.join("stack/config")], marked).left;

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

/// A directory of root's above the one looked at is named, given back by itself, and what
/// stands beneath it is held to whoever it goes back to.
#[cfg(unix)]
#[test]
fn a_directory_of_roots_above_the_one_looked_at_is_named() {
    let dir = Scratch::new("left-above");
    let home = real(&dir).join("home");
    made(&home, &[("settings/product/held", "root")]);
    roots(&home, &["settings"], true);

    let looked = left_by_root(&home.join("settings/product"), &[], marked);

    roots(&home, &["settings"], false);
    assert_eq!(
        told(&looked.left, &home),
        [
            ("settings".into(), false),
            ("settings/product/held".into(), false)
        ]
    );
    assert!(looked.unread.is_empty());
}

/// A file of root's that another name leads to is told apart, and keeps each directory it is in
/// from being given back with everything in it.
#[cfg(unix)]
#[test]
fn a_file_of_roots_with_another_name_is_told_apart_and_given_back_with_nothing() {
    let dir = Scratch::new("left-second");
    let home = real(&dir).join("home");
    let outside = real(&dir).join("outside");
    made(&home, &[("own/deep/one", "root"), ("alone", "root")]);
    assert!(write_shared(&outside, b"root").is_ok());
    assert!(std::fs::hard_link(&outside, home.join("own/deep/second")).is_ok());
    let theirs = ["own/deep", "own"];
    roots(&home, &theirs, true);

    let found = left_by_root(&home, &[], marked).left;

    roots(&home, &theirs, false);
    let told: Vec<(PathBuf, bool, bool)> = found
        .iter()
        .filter_map(|one| Some((one.at.strip_prefix(&home).ok()?, one.whole, one.another)))
        .map(|(at, whole, another)| (at.to_path_buf(), whole, another))
        .collect();
    assert_eq!(
        told,
        [
            ("alone".into(), false, false),
            ("own".into(), false, false),
            ("own/deep".into(), false, false),
            ("own/deep/one".into(), false, false),
            ("own/deep/second".into(), false, true),
        ]
    );
}

/// Where nobody can be told to own anything, nothing is named.
#[test]
fn nothing_is_named_where_no_owner_can_be_read() {
    let dir = Scratch::new("left-ownerless");
    let home = real(&dir).join("home");
    made(&home, &[("held", "root")]);

    let looked = left_by_root(&home, &[], |_| None);

    assert!(looked.left.is_empty() && looked.unread.is_empty());
}

/// A directory that cannot be looked into is said, unless it is root's and named already.
#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_looked_into_is_said_and_never_passed_over() {
    use std::os::unix::fs::PermissionsExt as _;
    if crate::host::running_as().is_some_and(|(user, _)| user == 0) {
        return;
    }
    let dir = Scratch::new("left-closed");
    let home = real(&dir).join("home");
    made(&home, &[("theirs/held", "root"), ("roots/held", "root")]);
    let closed = |mode: u32| {
        for (name, mode) in [("theirs", mode | 0o200), ("roots", mode)] {
            let permissions = std::fs::Permissions::from_mode(mode);
            assert!(std::fs::set_permissions(home.join(name), permissions).is_ok());
        }
    };
    closed(0o000);

    let looked = left_by_root(&home, &[], marked);

    closed(0o700);
    assert_eq!(told(&looked.left, &home), [("roots".into(), false)]);
    assert_eq!(looked.unread, [home.join("theirs")]);
}

/// A directory of root's that cannot be looked into is said nothing of where the one it stands in
/// is root's too.
#[cfg(unix)]
#[test]
fn a_closed_directory_of_roots_in_one_of_roots_is_not_said() {
    use std::os::unix::fs::PermissionsExt as _;
    if crate::host::running_as().is_some_and(|(user, _)| user == 0) {
        return;
    }
    let dir = Scratch::new("left-roots-closed");
    let home = real(&dir).join("home");
    made(&home, &[("closed/held", "root")]);
    let closed = |mode: u32| {
        let permissions = std::fs::Permissions::from_mode(mode);
        assert!(std::fs::set_permissions(home.join("closed"), permissions).is_ok());
    };
    let looked = |whose: fn(&std::fs::Metadata) -> Option<Owned>| {
        closed(0o000);
        let looked = left_by_root(&home, &[], whose);
        closed(0o700);
        looked
    };

    let roots = looked(|_| {
        Some(Owned {
            uid: 0,
            gid: 0,
            mode: 0,
        })
    });
    let somebodys = looked(|_| {
        Some(Owned {
            uid: 1000,
            gid: 1000,
            mode: 0,
        })
    });

    assert!(
        roots.left.is_empty() && roots.unread.is_empty(),
        "{roots:?}"
    );
    assert_eq!(somebodys.unread, [home.join("closed")]);
}

/// What is reached through a link is named where it is, given back to whoever its real directory
/// belongs to, and nothing is named by the link.
#[cfg(unix)]
#[test]
fn what_a_link_leads_to_is_named_where_it_is() {
    let dir = Scratch::new("left-linked");
    let home = real(&dir).join("home");
    let away = real(&dir).join("away");
    made(&away, &[("settings/product/held", "root")]);
    assert!(shared_directory(&home).is_ok());
    let way = home.join("way");
    assert!(std::os::unix::fs::symlink(away.join("settings"), &way).is_ok());
    roots(&away, &["settings"], true);

    let looked = left_by_root(&way.join("product"), &[], marked);

    roots(&away, &["settings"], false);
    assert_eq!(looked.real, away.join("settings/product"));
    assert_eq!(
        told(&looked.left, &away),
        [
            ("settings".into(), false),
            ("settings/product/held".into(), false)
        ]
    );
    assert!(looked.left.iter().all(|one| !one.at.starts_with(&home)));
}

/// A file in a directory that may be listed and not entered is said to be unread, and what
/// stands above a path that is not there is passed over.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_looked_at_is_said_and_a_way_that_is_not_there_is_not() {
    use std::os::unix::fs::PermissionsExt as _;
    if crate::host::running_as().is_some_and(|(user, _)| user == 0) {
        return;
    }
    let dir = Scratch::new("left-listed");
    let home = real(&dir).join("home");
    made(&home, &[("theirs/held", "somebody's")]);
    let theirs = home.join("theirs");
    let to = |mode: u32| std::fs::set_permissions(&theirs, std::fs::Permissions::from_mode(mode));
    assert!(to(0o600).is_ok());

    let looked = left_by_root(&home, &[], marked);

    assert!(to(0o700).is_ok());
    assert_eq!(looked.unread, [theirs.join("held")]);
    let gone = left_by_root(&home.join("gone/deeper/still"), &[], marked);
    assert_eq!(
        (gone.unread, told(&gone.left, &home)),
        (Vec::new(), Vec::new())
    );
}
