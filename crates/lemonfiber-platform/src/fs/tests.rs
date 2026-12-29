use std::fs::{File, OpenOptions};
use std::path::PathBuf;

use super::{
    changed, directory, numbered, owned, owner_only, plain_files, private_directory, same_file,
    set_mode, set_mode_at, unfollowed_unwaiting, volume, write_owner_only, OWNER_DIRECTORY,
    OWNER_FILE, PERMISSION_BITS, SHARED_FILE,
};
use crate::scratch::Scratch;

/// The permission bits of what is at `at`, where the platform keeps them.
fn mode(at: &std::path::Path) -> Option<u32> {
    let meta = std::fs::metadata(at).ok()?;
    owned(&meta).map(|owned| owned.mode & PERMISSION_BITS)
}

#[test]
fn a_private_directory_is_made_with_its_parents_and_only_where_asked() {
    let dir = Scratch::new("fs");
    let deep = dir.path().join("a").join("b");

    assert!(private_directory(&deep, false).is_err());
    assert!(private_directory(&deep, true).is_ok());
    assert!(
        private_directory(&deep, false).is_err(),
        "it is there already"
    );

    assert!(deep.is_dir());
    if let Some(found) = mode(&deep) {
        assert_eq!(found, OWNER_DIRECTORY);
    }
}

#[test]
fn a_directory_already_there_is_left_as_it_was() {
    let dir = Scratch::new("fs");
    let before = mode(dir.path());

    assert!(directory(dir.path(), true, OWNER_DIRECTORY).is_ok());

    assert_eq!(mode(dir.path()), before);
}

#[test]
fn an_owner_only_file_is_made_readable_by_its_owner_alone() {
    let dir = Scratch::new("fs");
    let at = dir.path().join("kept");

    let made = owner_only(OpenOptions::new().write(true).create_new(true)).open(&at);

    assert!(made.is_ok());
    if let Some(found) = mode(&at) {
        assert_eq!(found, OWNER_FILE);
    }
}

#[test]
fn a_mode_is_set_through_the_handle_and_by_the_name() {
    let dir = Scratch::new("fs");
    let at = dir.path().join("shared");
    let _ = std::fs::write(&at, "held");

    assert!(set_mode_at(&at, SHARED_FILE).is_ok());
    if let Some(found) = mode(&at) {
        assert_eq!(found, SHARED_FILE);
    }

    let file = File::open(&at);
    assert!(file.is_ok_and(|file| set_mode(&file, OWNER_FILE).is_ok()));
    if let Some(found) = mode(&at) {
        assert_eq!(found, OWNER_FILE);
    }
}

#[test]
fn an_unfollowed_open_reads_a_plain_file() {
    let dir = Scratch::new("fs");
    let at = dir.path().join("plain");
    let _ = std::fs::write(&at, "plain");

    let read = unfollowed_unwaiting(OpenOptions::new().read(true))
        .open(&at)
        .and_then(|mut file| {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut file, &mut text).map(|_| text)
        });

    assert_eq!(read.ok().as_deref(), Some("plain"));
}

#[test]
fn two_names_of_one_file_read_as_one_and_another_file_does_not() {
    let dir = Scratch::new("fs");
    let (one, other, linked) = (
        dir.path().join("one"),
        dir.path().join("other"),
        dir.path().join("linked"),
    );
    let _ = std::fs::write(&one, "one");
    let _ = std::fs::write(&other, "one");
    let _ = std::fs::hard_link(&one, &linked);
    let read = |at: &PathBuf| std::fs::metadata(at).ok();

    let (Ok(held), Some(one_read), Some(other_read), Some(linked_read)) =
        (File::open(&one), read(&one), read(&other), read(&linked))
    else {
        unreachable!("the three files were just written");
    };

    assert!(same_file(&held, &linked));
    assert!(!same_file(&held, &other));
    assert!(!same_file(&held, &dir.path().join("absent")));
    assert_eq!(
        numbered(&one, &one_read).file,
        numbered(&linked, &linked_read).file
    );
    assert_eq!(numbered(&one, &one_read).links, 2);
    assert!(volume(&one, &one_read).is_some());
    assert_eq!(volume(&one, &one_read), volume(&other, &other_read));
}

#[test]
fn a_file_written_has_changed_since_the_epoch() {
    let dir = Scratch::new("fs");
    let at = dir.path().join("written");
    let _ = std::fs::write(&at, "written");

    let meta = std::fs::metadata(&at);

    assert!(meta.is_ok_and(|meta| changed(&meta).is_some_and(|at| at > 0)));
}

#[cfg(unix)]
#[test]
fn a_link_is_made_to_a_directory_and_an_open_through_one_is_refused() {
    use super::link_directory;
    let dir = Scratch::new("fs");
    let (target, link) = (dir.path().join("target"), dir.path().join("link"));
    let _ = std::fs::create_dir_all(&target);
    let _ = std::fs::write(target.join("held"), "held");
    let file_link = dir.path().join("file-link");
    let _ = std::os::unix::fs::symlink(target.join("held"), &file_link);

    assert!(link_directory(&target, &link).is_ok());

    assert!(link.join("held").is_file());
    assert!(std::fs::symlink_metadata(&link).is_ok_and(|found| found.is_symlink()));
    assert!(unfollowed_unwaiting(OpenOptions::new().read(true))
        .open(&file_link)
        .is_err());
    assert!(super::unfollowed(OpenOptions::new().read(true))
        .open(&file_link)
        .is_err());
}

#[cfg(unix)]
#[test]
fn a_path_is_handed_to_whoever_already_owns_it() {
    let dir = Scratch::new("fs");
    let at = dir.path().join("owned");
    let _ = std::fs::write(&at, "owned");
    let found = std::fs::symlink_metadata(&at)
        .ok()
        .and_then(|meta| owned(&meta));

    let Some(found) = found else {
        unreachable!("a Unix file has an owner");
    };

    assert!(super::hand_over(&at, found.uid, found.gid).is_ok());
}

/// Whether a name is led by a dot, which is what the walk below is told to leave out.
fn dotted(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}

/// What `plain_files` finds beneath `root`, sorted, with `/` between the names.
fn walked(root: &std::path::Path) -> Vec<String> {
    let mut found: Vec<String> = plain_files(root, dotted)
        .unwrap_or_default()
        .iter()
        .map(|path| {
            path.components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect();
    found.sort();
    found
}

#[test]
fn the_plain_files_are_every_file_but_those_left_out_and_beneath_one() {
    let dir = Scratch::new("plain");
    let root = dir.path();
    for made in ["assets", ".git/objects", ".well-known"] {
        assert!(std::fs::create_dir_all(root.join(made)).is_ok());
    }
    for (file, holding) in [
        ("index.html", "page"),
        ("assets/a-long-file-name.js", "script"),
        (".env", "kept"),
        (".gitattributes", "kept"),
        (".git/objects/pack", "kept"),
        (".well-known/security.txt", "kept"),
        ("assets/.hidden.js", "kept"),
    ] {
        assert!(std::fs::write(root.join(file), holding).is_ok());
    }
    assert_eq!(
        walked(root),
        ["assets/a-long-file-name.js", "index.html"],
        "every name is the one its directory lists, and none left out is"
    );
}

#[test]
fn a_directory_that_cannot_be_listed_is_an_error() {
    let dir = Scratch::new("plain-absent");
    assert!(plain_files(&dir.path().join("absent"), dotted).is_err());
}

#[cfg(unix)]
#[test]
fn a_link_is_never_a_plain_file_nor_a_way_to_one() {
    use std::os::unix::fs::symlink as linked;
    links_are_left_out(
        |original, link| linked(original, link),
        |original, link| linked(original, link),
    );
}

#[cfg(windows)]
#[test]
fn a_link_is_never_a_plain_file_nor_a_way_to_one() {
    links_are_left_out(
        |original, link| std::os::windows::fs::symlink_file(original, link),
        |original, link| std::os::windows::fs::symlink_dir(original, link),
    );
}

/// A link to a file and a link to a directory, each beneath the walked root and
/// pointing at a dot-led file, a directory outside, and a file outside, are none of
/// them walked.
fn links_are_left_out(
    file: fn(&std::path::Path, &std::path::Path) -> std::io::Result<()>,
    directory: fn(&std::path::Path, &std::path::Path) -> std::io::Result<()>,
) {
    let dir = Scratch::new("plain-links");
    let root = dir.path().join("app");
    let outside = dir.path().join("outside");
    assert!(std::fs::create_dir_all(&root).is_ok());
    assert!(std::fs::create_dir_all(&outside).is_ok());
    assert!(std::fs::write(root.join("index.html"), "page").is_ok());
    assert!(std::fs::write(root.join(".env"), "kept").is_ok());
    assert!(std::fs::write(outside.join("secret.txt"), "kept").is_ok());
    assert!(file(&root.join(".env"), &root.join("env.txt")).is_ok());
    assert!(file(&outside.join("secret.txt"), &root.join("secret.txt")).is_ok());
    assert!(directory(&outside, &root.join("assets")).is_ok());
    assert_eq!(walked(&root), ["index.html"]);
}

/// A file is replaced whole and never written in place.
///
/// Asked through a handle opened on the file before the write: a file truncated and
/// rewritten in place would show that handle the new bytes or none, and one moved into
/// place leaves it the file it opened. A stop part-way through the write is the case this
/// stands in for: whatever a reader holds is a whole file.
#[cfg(unix)]
#[test]
fn a_file_is_replaced_whole_owner_only_and_never_written_in_place() {
    use std::io::Read as _;

    let dir = Scratch::new("replaced");
    let path = dir.path().join("record");
    assert!(write_owner_only(&path, b"before\n").is_ok());
    let held = File::open(&path);
    assert!(held.is_ok(), "the file opens: {held:?}");

    assert!(write_owner_only(&path, b"after\n").is_ok());

    let mut seen = String::new();
    let read = held.and_then(|mut file| file.read_to_string(&mut seen));
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(seen, "before\n", "what a reader held was left whole");
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("after\n")
    );
    assert_eq!(mode(&path), Some(OWNER_FILE));
    assert!(!dir.path().join("record.writing").exists());
}

/// A write that cannot be moved into place leaves what was there, and nothing beside it.
#[test]
fn a_write_that_cannot_be_moved_into_place_leaves_no_staging_file() {
    let dir = Scratch::new("unmoved");
    let path = dir.path().join("record");
    assert!(std::fs::create_dir_all(path.join("occupied")).is_ok());

    assert!(write_owner_only(&path, b"A=1\n").is_err());

    assert!(
        path.join("occupied").is_dir(),
        "what was there is still there"
    );
    assert!(
        !dir.path().join("record.writing").exists(),
        "and the staging file went with the failure"
    );
}

/// Something at the staging name that will not be cleared fails the write, and the file
/// still reads as it was.
#[test]
fn something_kept_at_the_staging_name_fails_the_write_and_leaves_the_file() {
    let dir = Scratch::new("held-staging");
    let path = dir.path().join("record");
    assert!(write_owner_only(&path, b"A=1\n").is_ok());
    assert!(std::fs::create_dir_all(dir.path().join("record.writing").join("held")).is_ok());

    assert!(write_owner_only(&path, b"A=2\n").is_err());

    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("A=1\n")
    );
}

/// A link planted at the staging name is never written through, so whoever can write the
/// directory cannot have the bytes or the owner-only mode land on another file.
#[cfg(unix)]
#[test]
fn a_link_planted_at_the_staging_name_is_never_followed() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = Scratch::new("planted");
    let path = dir.path().join("record");
    let operator = dir.path().join("operator.env");
    assert!(std::fs::write(&operator, "SECRET=kept\n").is_ok());
    assert!(std::fs::set_permissions(&operator, std::fs::Permissions::from_mode(0o644)).is_ok());
    assert!(std::os::unix::fs::symlink(&operator, dir.path().join("record.writing")).is_ok());

    assert!(write_owner_only(&path, b"minted\n").is_ok());

    assert_eq!(
        std::fs::read_to_string(&operator).ok().as_deref(),
        Some("SECRET=kept\n")
    );
    assert_eq!(
        mode(&operator),
        Some(SHARED_FILE),
        "the other file kept its mode"
    );
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("minted\n")
    );
}

/// A link where the file goes is replaced by the file rather than written through.
#[cfg(unix)]
#[test]
fn a_link_where_the_file_goes_is_replaced_rather_than_followed() {
    let dir = Scratch::new("linked");
    let path = dir.path().join("record");
    let elsewhere = dir.path().join("elsewhere");
    assert!(std::fs::write(&elsewhere, "theirs\n").is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, &path).is_ok());

    assert!(write_owner_only(&path, b"ours\n").is_ok());

    assert_eq!(
        std::fs::read_to_string(&elsewhere).ok().as_deref(),
        Some("theirs\n"),
        "what the link pointed at is untouched"
    );
    assert!(std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()));
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("ours\n")
    );
}

/// A link put back at the staging name after it was cleared is not created through: the
/// create is refused, and the file the link points at is untouched.
///
/// Asked of the create directly, because the moment between the clearing and the create
/// cannot be staged from outside.
#[cfg(unix)]
#[test]
fn a_link_at_the_staging_name_is_never_created_through() {
    let dir = Scratch::new("relinked");
    let operator = dir.path().join("operator.env");
    assert!(std::fs::write(&operator, "SECRET=kept\n").is_ok());
    let staging = dir.path().join("record.writing");
    assert!(std::os::unix::fs::symlink(&operator, &staging).is_ok());
    let dangling = dir.path().join("gone.writing");
    let nowhere = dir.path().join("made-by-a-link");
    assert!(std::os::unix::fs::symlink(&nowhere, &dangling).is_ok());

    assert!(super::created(&staging, super::OWNER_FILE).is_err());
    assert!(super::created(&dangling, super::OWNER_FILE).is_err());
    assert_eq!(
        std::fs::read_to_string(&operator).ok().as_deref(),
        Some("SECRET=kept\n")
    );
    assert!(
        !nowhere.exists(),
        "a dangling link made nothing where it pointed"
    );
}

#[test]
fn a_file_opened_is_made_once_and_left_as_it_is_after() {
    let dir = Scratch::new("opened-once");
    let at = dir.path().join("lock");

    assert!(super::opened(&at, OWNER_FILE, false).is_ok());
    assert!(std::fs::write(&at, "held").is_ok());
    assert!(super::opened(&at, OWNER_FILE, false).is_ok());

    assert_eq!(std::fs::read_to_string(&at).ok().as_deref(), Some("held"));
    assert!(super::opened(&dir.path().join("none/lock"), OWNER_FILE, false).is_err());
    assert!(super::opened(dir.path(), OWNER_FILE, false).is_err());
    assert!(super::created(&at, OWNER_FILE).is_err());
}

#[test]
fn what_is_taken_away_goes_alone_or_with_all_it_holds() {
    let dir = Scratch::new("taken-away");
    let at = |name: &str| dir.path().join(name);
    assert!(super::shared_directory(&at("one/two")).is_ok());
    assert!(std::fs::write(at("one/two/file"), "held").is_ok());

    assert!(super::remove_directory(at("one/two")).is_err());
    assert!(super::renamed(&at("one/two/file"), &at("one/two/moved")).is_ok());
    assert!(super::remove_file(at("one/two/moved")).is_ok());
    assert!(super::remove_file(at("one/two/moved")).is_err());
    assert!(super::remove_directory(at("one/two")).is_ok());
    assert!(std::fs::write(at("one/file"), "held").is_ok());
    assert!(super::remove_whole(at("one")).is_ok());
    assert!(!at("one").exists());
    assert!(super::remove_whole(at("one/none")).is_ok());
}

/// A file is this writer's own where it is theirs, or, where root writes, where it belongs to
/// whoever its directory does.
#[cfg(unix)]
#[test]
fn a_file_root_made_for_the_operator_is_its_own() {
    use std::os::unix::fs::chown;
    let dir = Scratch::new("owner-kept");
    let at = dir.path().join("reading");
    assert!(super::write_owner_only(&at, b"held").is_ok());
    let kept = || std::fs::symlink_metadata(&at).is_ok_and(|meta| super::owner_kept(&at, &meta));
    assert!(kept());

    if rustix::process::geteuid().is_root() {
        assert!(chown(dir.path(), Some(1000), Some(1000)).is_ok());
        assert!(chown(&at, Some(1000), Some(1000)).is_ok());
        assert!(kept());
        assert!(chown(&at, Some(1002), Some(1002)).is_ok());
        assert!(!kept());
        assert!(chown(&at, Some(0), Some(0)).is_ok());
    }
    assert!(super::set_mode_at(&at, 0o644).is_ok());
    assert!(!kept());
}
