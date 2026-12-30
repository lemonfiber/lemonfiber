use std::ffi::OsStr;
use std::io::Write as _;
use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use std::path::Path;

use rustix::process::geteuid;

use super::Unpacking;
use crate::scratch::Scratch;

/// How a staging directory's name begins here.
const BEGINS: &str = ".unpacking-";

/// The user and group the directory belongs to where root runs these.
const OPERATOR: (u32, u32) = (1000, 1001);

/// `name` as an entry's name.
fn os(name: &str) -> &OsStr {
    OsStr::new(name)
}

/// A directory to unpack into beneath `dir`, the operator's where root runs this, beside one
/// that holds a file of nobody's here.
fn target(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let (target, outside) = (dir.join("target"), dir.join("outside"));
    assert!(std::fs::create_dir(&target).is_ok() && std::fs::create_dir(&outside).is_ok());
    assert!(std::fs::write(outside.join("held"), "theirs").is_ok());
    if geteuid().is_root() {
        let (uid, gid) = OPERATOR;
        assert!(std::os::unix::fs::chown(&target, Some(uid), Some(gid)).is_ok());
    }
    (target, outside)
}

fn begun(at: &Path) -> Unpacking {
    Unpacking::begin(at, BEGINS).unwrap_or_else(|why| unreachable!("it was not begun: {why}"))
}

fn put(into: &Unpacking, above: &[&OsStr], last: &str, mode: u32) -> bool {
    into.file(above, os(last), mode)
        .and_then(|mut file| file.write_all(b"ours"))
        .is_ok()
}

fn only_theirs(outside: &Path) -> bool {
    let held = std::fs::read_to_string(outside.join("held"));
    let count = std::fs::read_dir(outside).map(Iterator::count);
    held.ok().as_deref() == Some("theirs") && count.ok() == Some(1)
}

/// What is unpacked lands in one move, belongs to whoever the directory does, takes the place
/// of what stood there, and leaves nothing of the unpacking behind.
#[test]
fn what_is_unpacked_takes_its_place_and_belongs_to_whoever_the_directory_does() {
    let dir = Scratch::new("unpacked");
    let (target, _) = target(dir.path());
    let stopped = target.join(format!("{BEGINS}{}", "0".repeat(32)));
    assert!(std::fs::create_dir(&stopped).is_ok());
    assert!(std::fs::write(target.join(format!("{BEGINS}notes")), "theirs").is_ok());
    assert!(Unpacking::swept(&target, BEGINS).is_ok());
    assert!(!stopped.exists());
    assert!(std::fs::write(target.join("one"), "before").is_ok());

    let into = begun(&target);
    assert!(!into.holds_a_file().unwrap_or(true));
    assert!(into.directory(&[os("deep"), os("er")]).is_ok());
    assert!(put(&into, &[os("deep"), os("er")], "file", 0o600));
    assert!(put(&into, &[], "one", 0o600));
    assert!(into.holds_a_file().unwrap_or_default());
    let mut staged = into.staged().unwrap_or_default();
    staged.sort();
    assert_eq!(staged, ["deep", "one"]);
    assert!(into.stands(os("one")) && !into.stands(os("deep")));
    assert!(into.set_aside(os("one"), os("one.replaced")).is_ok());
    assert!(into.place(os("one")).is_ok() && into.place(os("deep")).is_ok());
    assert!(into.take_away(os("one.replaced")).is_ok());
    assert!(into.end().is_ok());

    let whose = std::fs::metadata(&target).map(|found| (found.uid(), found.gid()));
    for landed in ["one", "deep", "deep/er", "deep/er/file"] {
        let found = std::fs::symlink_metadata(target.join(landed));
        let found = found.map(|found| (found.uid(), found.gid()));
        assert_eq!(found.ok(), whose.as_ref().ok().copied(), "{landed}");
    }
    let read = std::fs::read_to_string(target.join("one"));
    assert_eq!(read.ok().as_deref(), Some("ours"));
    let left = std::fs::read_dir(&target).map(Iterator::count);
    assert_eq!(left.ok(), Some(3));
}

/// A link put where the staging directory was, once it is held, is neither written through nor
/// taken away with what it leads to.
#[test]
fn a_link_put_in_place_of_the_staging_directory_leads_nowhere() {
    let dir = Scratch::new("unpacked-swapped");
    let (target, outside) = target(dir.path());
    let into = begun(&target);
    let moved = target.join("moved");
    assert!(std::fs::rename(into.at(), &moved).is_ok());
    assert!(symlink(&outside, into.at()).is_ok());

    assert!(put(&into, &[], "file", 0o600));
    assert!(into.directory(&[os("one")]).is_ok());
    assert!(into.place(os("file")).is_ok());
    assert!(into.end().is_ok());

    assert!(only_theirs(&outside));
    assert!(target.join("file").is_file());
    assert!(moved.join("one").is_dir());
}

/// A link on the way to an entry is refused, one at its name is replaced, and one in what is
/// taken away is taken away itself.
#[test]
fn a_link_among_what_is_unpacked_is_never_followed() {
    let dir = Scratch::new("unpacked-linked");
    let (target, outside) = target(dir.path());
    let into = begun(&target);
    assert!(into.directory(&[os("deep")]).is_ok());
    assert!(symlink(&outside, into.at().join("deep/way")).is_ok());
    assert!(symlink(outside.join("held"), into.at().join("last")).is_ok());

    assert!(!put(&into, &[os("deep"), os("way")], "new", 0o600));
    assert!(into.directory(&[os("deep"), os("way"), os("one")]).is_err());
    assert!(put(&into, &[], "last", 0o600));
    assert!(into.end().is_ok());

    assert!(only_theirs(&outside));
}

/// None of the bits that run a program as somebody else is kept, which is asked before anything
/// is written, since a platform may take them away itself where something is.
#[test]
fn a_file_is_unpacked_without_the_bits_that_change_who_runs_it() {
    let dir = Scratch::new("unpacked-mode");
    let (target, _) = target(dir.path());
    let into = begun(&target);

    let made = into.file(&[], os("program"), 0o6755);

    assert!(made.is_ok(), "{made:?}");
    let found = std::fs::metadata(into.at().join("program"));
    let bits = found.map(|found| found.permissions().mode() & 0o7000);
    assert_eq!(bits.ok(), Some(0));
}
