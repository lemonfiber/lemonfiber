use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

use super::{beside, created, directory, over, plainly, written};
use crate::fs::{
    prepared, private_directory, shared_directory, write_owner_only, write_shared, OWNER_FILE,
};
use crate::scratch::Scratch;

/// The user and group the configuration belongs to.
const OPERATOR: (u32, u32) = (1000, 1001);

/// The variable that says these tests are to be run by root.
const BY_ROOT: &str = "LEMONFIBER_TESTED_BY_ROOT";

/// Who owns `at` and its permission bits, no link followed.
fn owned(at: &Path) -> Option<(u32, u32, u32)> {
    let found = std::fs::symlink_metadata(at).ok()?;
    Some((found.uid(), found.gid(), found.permissions().mode() & 0o777))
}

/// Whether the operator, and nobody else, runs `program` to a good end.
fn operator_runs(program: &str) -> bool {
    let mut shell = Command::new("/bin/sh");
    shell.args(["-c", program]).uid(OPERATOR.0).gid(OPERATOR.1);
    shell.status().is_ok_and(|ended| ended.success())
}

/// Run by root in a directory of the operator's, makes each thing lemonfiber makes there and
/// has the operator read and change it; run by anybody else, leaves everything the writer's.
#[test]
fn what_root_writes_in_the_operators_directory_the_operator_reads_and_changes() {
    let dir = Scratch::new("operators");
    let home = dir.path().join("home");
    assert!(std::fs::create_dir(&home).is_ok());
    let us = owned(&home).map(|(uid, gid, _)| (uid, gid));
    let as_root = us.is_some_and(|(uid, _)| uid == 0);
    assert!(
        as_root || std::env::var_os(BY_ROOT).is_none(),
        "{BY_ROOT} says root runs this, and root does not"
    );
    if as_root {
        let given = std::os::unix::fs::chown(&home, Some(OPERATOR.0), Some(OPERATOR.1));
        assert!(given.is_ok());
    }
    let theirs = if as_root { Some(OPERATOR) } else { us };

    let settings = home.join("config/lemonfiber/.env");
    assert!(private_directory(&home.join("config/lemonfiber"), true).is_ok());
    assert!(write_owner_only(&settings, b"KEY=old\n").is_ok());
    assert!(write_owner_only(&settings, b"KEY=secret\n").is_ok());
    assert!(prepared(&home.join("config/lemonfiber/.lock"), OWNER_FILE).is_ok());
    assert!(private_directory(&home.join("config/lemonfiber/one"), false).is_ok());
    assert!(shared_directory(&home.join("data/stack")).is_ok());
    assert!(write_shared(&home.join("data/stack/file"), b"shared").is_ok());

    for (beneath, mode) in [
        ("config", 0o700),
        ("config/lemonfiber", 0o700),
        ("config/lemonfiber/.env", 0o600),
        ("config/lemonfiber/.lock", 0o600),
        ("config/lemonfiber/one", 0o700),
    ] {
        let found = owned(&home.join(beneath));
        assert_eq!(found.map(|(uid, gid, _)| (uid, gid)), theirs, "{beneath}");
        assert_eq!(found.map(|(_, _, mode)| mode), Some(mode), "{beneath}");
    }
    for beneath in ["data", "data/stack", "data/stack/file"] {
        let found = owned(&home.join(beneath)).map(|(uid, gid, _)| (uid, gid));
        assert_eq!(found, theirs, "{beneath}");
    }
    if as_root {
        let at = settings.display();
        assert!(operator_runs(&format!(
            "grep -q secret '{at}' && echo more >> '{at}'"
        )));
        assert!(operator_runs(&format!("rm '{at}' && echo theirs > '{at}'")));
    }
}

/// A link where a file is made is refused, one at a name written over is replaced, and
/// nothing either points at is written or changes hands.
#[test]
fn a_link_in_the_way_is_never_written_through() {
    let dir = Scratch::new("in-the-way");
    let outside = dir.path().join("outside");
    assert!(std::fs::write(&outside, "theirs").is_ok());
    let before = owned(&outside);
    let link = dir.path().join("link");
    assert!(symlink(&outside, &link).is_ok());
    let staged = dir.path().join("record.writing");
    assert!(symlink(&outside, &staged).is_ok());

    assert!(created(&link, OWNER_FILE).is_err());
    let record = dir.path().join("record");
    let name = std::ffi::OsStr::new("record.writing");
    assert!(written(&record, name, b"ours", OWNER_FILE).is_ok());
    assert!(directory(&link, false, 0o700).is_err());
    assert!(directory(&link, true, 0o700).is_err());

    assert_eq!(owned(&outside), before);
    assert_eq!(
        std::fs::read(&outside).ok().as_deref(),
        Some(b"theirs".as_slice())
    );
    assert!(std::fs::symlink_metadata(&record).is_ok_and(|found| found.is_file()));
}

/// Written over plainly, a link, a second name and a directory are refused with what they lead
/// to untouched, and a plain file holds what was written alone.
#[test]
fn a_file_written_over_plainly_leads_nowhere_else() {
    let dir = Scratch::new("plainly");
    let outside = dir.path().join("outside");
    assert!(std::fs::write(&outside, "theirs").is_ok());
    let at = |name: &str| dir.path().join(name);
    assert!(symlink(&outside, at("link")).is_ok());
    assert!(std::fs::hard_link(&outside, at("second")).is_ok());
    assert!(std::fs::create_dir(at("directory")).is_ok());
    assert!(std::fs::write(at("plain"), "longer than what follows").is_ok());
    let over_plainly =
        |name: &str| beside(&at(name)).and_then(|(here, name)| plainly(&here, name, b"ours"));

    for led in ["link", "second", "directory", "missing"] {
        assert!(over_plainly(led).is_err(), "{led}");
    }
    assert!(over_plainly("plain").is_ok());

    let read = |at: &Path| std::fs::read_to_string(at).ok();
    assert_eq!(read(&outside).as_deref(), Some("theirs"));
    assert_eq!(read(&at("plain")).as_deref(), Some("ours"));
}

/// Run by root, a link in a directory of the operator's is refused and what it points at is
/// left; run by anybody else, a link is followed as any program follows it.
#[test]
fn root_is_led_nowhere_by_a_link_in_a_directory_of_somebody_elses() {
    let dir = Scratch::new("led");
    let home = dir.path().join("home");
    let outside = dir.path().join("outside");
    assert!(std::fs::create_dir(&home).is_ok());
    assert!(std::fs::write(&outside, "roots").is_ok());
    let as_root = owned(&home).is_some_and(|(uid, _, _)| uid == 0);
    if as_root {
        let given = std::os::unix::fs::chown(&home, Some(OPERATOR.0), Some(OPERATOR.1));
        assert!(given.is_ok());
    }
    let link = home.join("known.json");
    assert!(symlink(&outside, &link).is_ok());

    let wrote = write_shared(&link, b"ours");

    let held = std::fs::read_to_string(&outside).ok();
    assert_eq!(wrote.is_ok(), !as_root);
    assert_eq!(
        held.as_deref(),
        Some(if as_root { "roots" } else { "ours" })
    );
    assert!(over(Path::new("/"), b"ours").is_err());
}

#[test]
fn a_directory_is_made_where_one_is_missing_and_a_path_naming_none_is_refused() {
    let dir = Scratch::new("missing");
    let deep = dir.path().join("one/two/three");

    assert!(directory(&deep, false, 0o700).is_err());
    assert!(directory(&deep, true, 0o700).is_ok());
    assert!(directory(&deep, true, 0o700).is_ok());
    assert!(deep.is_dir());
    assert!(directory(Path::new(""), true, 0o700).is_ok());
    assert!(directory(&dir.path().join("four/.."), true, 0o700).is_err());
    assert!(created(Path::new("/"), OWNER_FILE).is_err());
}
