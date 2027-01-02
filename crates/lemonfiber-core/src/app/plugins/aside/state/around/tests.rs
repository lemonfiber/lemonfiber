use std::path::{Path, PathBuf};

use lemonfiber_fixtures::scratch::Scratch;

use super::{put, put_aside, set_aside};

/// Write `text` at `inside` of `at`, with every directory on the way.
fn wrote(at: &Path, inside: &str, text: &str) {
    let to = at.join(inside);
    let above = to.parent().unwrap_or(at);
    assert!(std::fs::create_dir_all(above).is_ok());
    assert!(std::fs::write(to, text).is_ok());
}

/// What the file at `inside` of `at` holds.
fn read(at: &Path, inside: &str) -> Option<String> {
    std::fs::read_to_string(at.join(inside)).ok()
}

/// A tree kept, with the one it goes in place of.
fn trees(name: &str) -> (Scratch, PathBuf, PathBuf) {
    let dir = Scratch::new(name);
    let (from, at) = (dir.join("from"), dir.join("at"));
    wrote(&from, "cache/index", "older");
    wrote(&from, "files/notes/one", "older");
    wrote(&at, "cache/index", "newer");
    wrote(&at, "cache/since", "newer");
    wrote(&at, "files/notes/two", "newer");
    wrote(&at, "files/library/a.epub", "a book");
    wrote(&at, "since", "newer");
    (dir, from, at)
}

#[test]
fn everything_but_what_people_put_there_goes_back() {
    let (_dir, from, at) = trees("around-back");

    let done = put(&from, &at, &["files/library".into()]);

    assert!(done.is_ok(), "{done:?}");
    assert_eq!(read(&at, "files/library/a.epub").as_deref(), Some("a book"));
    assert_eq!(read(&at, "cache/index").as_deref(), Some("older"));
    assert_eq!(read(&at, "files/notes/one").as_deref(), Some("older"));
    for since in ["cache/since", "files/notes/two", "since"] {
        assert_eq!(read(&at, since), None, "{since}");
    }
}

/// Cut off after any number of its entries were placed, it comes to the same when done over.
#[test]
fn what_was_cut_off_is_done_over() {
    let (_dir, from, at) = trees("around-over");
    assert!(std::fs::remove_dir_all(at.join("cache")).is_ok());
    assert!(std::fs::rename(from.join("cache"), at.join("cache")).is_ok());
    wrote(&from, "cache/index", "older");

    let done = put(&from, &at, &["files/library".into()]);

    assert!(done.is_ok(), "{done:?}");
    assert_eq!(read(&at, "files/library/a.epub").as_deref(), Some("a book"));
    assert_eq!(read(&at, "cache/index").as_deref(), Some("older"));
    assert_eq!(read(&at, "since"), None);
}

#[test]
fn what_people_put_there_wins_over_an_older_copy_and_an_empty_directory_does_not() {
    let (_dir, from, at) = trees("around-both");
    wrote(&from, "files/library/a.epub", "older");
    wrote(&from, "shelf/b.epub", "older");
    assert!(std::fs::create_dir_all(at.join("shelf")).is_ok());

    let done = put(&from, &at, &["files/library".into(), "shelf".into()]);

    assert!(done.is_ok(), "{done:?}");
    assert_eq!(read(&at, "files/library/a.epub").as_deref(), Some("a book"));
    assert_eq!(read(&at, "shelf/b.epub").as_deref(), Some("older"));
}

#[test]
fn nothing_kept_leaves_what_people_put_there_alone() {
    let (_dir, from, at) = trees("around-nothing");
    assert!(std::fs::create_dir_all(at.join("empty/deeper")).is_ok());

    let spared = ["files/library".into(), "empty/deeper/library".into()];
    let done = put(&from.join("not there"), &at, &spared);

    assert!(done.is_ok(), "{done:?}");
    assert_eq!(read(&at, "files/library/a.epub").as_deref(), Some("a book"));
    let left: Vec<_> = std::fs::read_dir(&at)
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.file_name())
        .collect();
    assert_eq!(left, ["files"]);

    let absent = at.join("absent");
    assert!(put(&from.join("not there"), &absent, &["library".into()]).is_ok());
    assert!(!absent.exists());
    assert!(put(&from, &absent, &["library".into()]).is_ok());
    assert_eq!(read(&absent, "cache/index").as_deref(), Some("older"));
}

/// A link that stands where people put things, or on the way there, stays, and nothing behind
/// one is written or taken away; the tree itself behind one is refused.
#[cfg(unix)]
#[test]
fn no_link_is_followed() {
    use std::os::unix::fs::symlink;
    let (dir, from, at) = trees("around-linked");
    let outside = dir.join("outside");
    wrote(&outside, "kept", "outside");
    wrote(&from, "shelf/older", "older");
    for name in ["shelf", "planted", "way"] {
        assert!(symlink(&outside, at.join(name)).is_ok());
    }

    let spared = ["shelf".into(), "way/library".into()];
    let done = put(&from, &at, &spared);

    assert!(done.is_ok(), "{done:?}");
    let is_link = |name: &str| {
        at.join(name)
            .symlink_metadata()
            .is_ok_and(|one| one.is_symlink())
    };
    assert!(is_link("shelf") && is_link("way") && !is_link("planted"));
    let held: Vec<_> = std::fs::read_dir(&outside)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(read(&outside, "kept").as_deref(), Some("outside"));

    assert!(put(&from, &at.join("shelf"), &spared).is_err());
    assert_eq!(read(&outside, "kept").as_deref(), Some("outside"));
}

/// What is put aside keeps its path, takes no name in use, and an empty directory stays.
#[test]
fn what_is_put_aside_is_moved_whole_and_covers_nothing() {
    let (dir, from, at) = trees("around-aside");
    let into = dir.join("kept");
    assert!(std::fs::create_dir_all(at.join("empty")).is_ok());
    let moving = ["files/library".into(), "empty".into(), "absent".into()];

    assert!(set_aside((&at, &from), &into, &moving, &|_| Ok(())).is_ok());
    wrote(&at, "files/library/b.epub", "another");
    assert!(set_aside((&at, &from), &into, &moving, &|_| Ok(())).is_ok());

    assert!(!at.join("files/library").exists() && at.join("empty").is_dir());
    assert_eq!(
        read(&into, "files/library/a.epub").as_deref(),
        Some("a book")
    );
    assert_eq!(
        read(&into, "files/library-2/b.epub").as_deref(),
        Some("another")
    );
    assert_eq!(read(&at, "files/notes/two").as_deref(), Some("newer"));
    let library = into.join("files/library");
    assert_eq!(
        put_aside(&into, Path::new("files/library")).ok(),
        Some(vec![library.clone(), library.with_file_name("library-2")])
    );
    assert_eq!(put_aside(&into, Path::new("empty")).ok(), Some(Vec::new()));
}

/// What is the same as what goes in its place is put aside nowhere, and one byte, one file or
/// one directory apart is not the same.
#[test]
fn only_what_differs_from_what_comes_back_is_put_aside() {
    for (name, inside, text) in [
        ("around-same", None, ""),
        ("around-byte", Some("files/library/a.epub"), "a bOok"),
        ("around-file", Some("files/library/b.epub"), "a book"),
        (
            "around-deeper",
            Some("files/library/Author/a.epub"),
            "a book",
        ),
    ] {
        let (dir, from, at) = trees(name);
        wrote(&from, "files/library/a.epub", "a book");
        if let Some(inside) = inside {
            wrote(&at, inside, text);
        }

        let done = set_aside(
            (&at, &from),
            &dir.join("kept"),
            &["files/library".into()],
            &|_| Ok(()),
        );

        assert!(done.is_ok(), "{done:?}");
        assert_eq!(dir.join("kept").exists(), inside.is_some(), "{name}");
        assert_eq!(
            at.join("files/library").exists(),
            inside.is_none(),
            "{name}"
        );
    }
}

/// Where it cannot be told whether anything is there, nothing is moved or taken away.
#[cfg(unix)]
#[test]
fn what_cannot_be_looked_at_is_not_taken_for_not_there() {
    use std::os::unix::fs::PermissionsExt as _;
    let (dir, from, at) = trees("around-shut");
    let mode = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(at.join("files"), mode).is_ok()
    };
    let moving = ["files/library".into()];
    assert!(mode(0o000));
    if std::fs::read_dir(at.join("files")).is_ok() {
        assert!(mode(0o755));
        return;
    }

    let aside = set_aside((&at, &from), &dir.join("kept"), &moving, &|_| Ok(()));
    let placed = put(&from, &at, &moving);

    assert!(mode(0o755));
    assert!(aside.is_err() && placed.is_err());
    assert_eq!(read(&at, "files/library/a.epub").as_deref(), Some("a book"));
}

/// Where files are put aside nobody can look who could not before: the directories made for it are
/// their owner's alone, and what was moved keeps its own mode.
#[cfg(unix)]
#[test]
fn what_is_put_aside_is_not_opened_to_anybody() {
    use std::os::unix::fs::PermissionsExt as _;
    let (dir, from, at) = trees("around-private");
    let into = dir.join("kept");
    let library = at.join("files/library");
    let open = std::fs::Permissions::from_mode(0o755);
    assert!(std::fs::set_permissions(&library, open).is_ok());

    assert!(set_aside((&at, &from), &into, &["files/library".into()], &|_| Ok(())).is_ok());

    let mode = |at: &Path| {
        let meta = std::fs::metadata(at).ok();
        meta.map(|meta| meta.permissions().mode() & 0o777)
    };
    assert_eq!(mode(&into), Some(0o700));
    assert_eq!(mode(&into.join("files")), Some(0o700));
    assert_eq!(mode(&into.join("files/library")), Some(0o755));
}

/// The newer version let nobody into its directory: it is put aside unread, under either name,
/// and the older tree goes back.
#[cfg(unix)]
#[test]
fn a_directory_that_lets_nobody_in_is_put_aside_unread() {
    use std::os::unix::fs::PermissionsExt as _;

    let (dir, from, at) = trees("around-shut");
    let mode = |at: &Path, mode| {
        std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode)).is_ok()
    };
    let shut = at.join("cache");
    assert!(mode(&shut, 0o000));
    let into = dir.join("at.kept-7");

    let told = std::cell::RefCell::new(Vec::new());
    let noting = |at: &Path| {
        told.borrow_mut().push(at.to_path_buf());
        Ok(())
    };
    let aside = set_aside((&at, &from), &into, &["cache".into()], &noting);
    let here = super::beside(&into, &shut);
    let done = put(
        &from,
        &at,
        std::slice::from_ref(&PathBuf::from("cache.kept-7")),
    );

    assert!(aside.is_ok() && done.is_ok(), "{aside:?} {done:?}");
    assert_eq!(here, at.join("cache.kept-7"));
    assert_eq!(
        told.take().contains(&here),
        here.exists(),
        "what stays there is on record"
    );
    let moved = [into.join("cache"), here]
        .into_iter()
        .find(|at| at.exists());
    let moved = moved.unwrap_or_default();
    assert!(mode(&moved, 0o700));
    assert_eq!(read(&moved, "since").as_deref(), Some("newer"));
    assert_eq!(read(&at, "cache/index").as_deref(), Some("older"));
}
