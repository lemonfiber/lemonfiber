use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

use super::super::reached::reached;
use super::{created, directory, given_over, opened, or_gone, written};
use crate::fs::settled::settle_root;
use crate::fs::{private_directory, shared_directory, write_owner_only, write_shared, OWNER_FILE};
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
    assert!(opened(&home.join("config/lemonfiber/.lock"), OWNER_FILE, false).is_ok());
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

/// A file already there is opened as it is and written at its end or over what it holds, and a
/// link, a directory and a pipe at its name are refused with what they lead to untouched.
#[test]
fn a_file_is_made_once_and_opened_after_and_nothing_but_a_plain_one_is() {
    use std::io::{Read as _, Write as _};
    let dir = Scratch::new("opened");
    let outside = dir.path().join("outside");
    assert!(std::fs::write(&outside, "theirs").is_ok());
    let at = |name: &str| dir.path().join(name);
    assert!(symlink(&outside, at("link")).is_ok());
    assert!(symlink(at("nowhere"), at("dangling")).is_ok());
    assert!(std::fs::create_dir(at("directory")).is_ok());
    assert!(Command::new("mkfifo")
        .arg(at("pipe"))
        .status()
        .is_ok_and(|ended| ended.success()));

    for led in ["link", "dangling", "directory", "pipe"] {
        for appending in [false, true] {
            assert!(opened(&at(led), OWNER_FILE, appending).is_err(), "{led}");
        }
    }
    assert!(!at("nowhere").exists());
    assert_eq!(
        std::fs::read_to_string(&outside).ok().as_deref(),
        Some("theirs")
    );

    for line in ["one\n", "two\n"] {
        let written = opened(&at("log"), OWNER_FILE, true)
            .and_then(|mut file| file.write_all(line.as_bytes()));
        assert!(written.is_ok());
    }
    let mut read = String::new();
    let whole =
        opened(&at("log"), OWNER_FILE, false).and_then(|mut file| file.read_to_string(&mut read));
    assert!(whole.is_ok());
    assert_eq!(read, "one\ntwo\n");
    assert_eq!(owned(&at("log")).map(|(_, _, mode)| mode), Some(OWNER_FILE));
}

/// Run by root, a second name the operator gave a file of root's is refused, where a file that
/// is there is opened and where it is written over; run by anybody else, it is a file of theirs.
#[test]
fn root_writes_no_file_through_a_second_name_the_operator_gave_it() {
    let dir = Scratch::new("second-name");
    let home = dir.path().join("home");
    let outside = dir.path().join("outside");
    assert!(std::fs::create_dir(&home).is_ok());
    assert!(std::fs::write(&outside, "roots").is_ok());
    let as_root = given_to_the_operator(&home);
    let second = home.join("outbound.log");
    assert!(std::fs::hard_link(&outside, &second).is_ok());

    assert_eq!(opened(&second, OWNER_FILE, true).is_ok(), !as_root);
    assert_eq!(write_shared(&second, b"ours").is_ok(), !as_root);
    let placed = super::super::created(&second, &home, OWNER_FILE);
    assert_eq!(placed.is_ok(), !as_root);

    let held = std::fs::read_to_string(&outside).ok();
    assert_eq!(
        held.as_deref(),
        Some(if as_root { "roots" } else { "ours" })
    );
    assert_eq!(owned(&outside).map(|(uid, _, _)| uid == 0), Some(as_root));
}

/// Run by root, a file of root's that stands in the operator's directory and that this run did
/// not make is neither opened nor given away: it may be a file of the system's whose own name has
/// gone since. One this run made is opened again, and one of the operator's always.
#[test]
fn root_neither_opens_nor_gives_away_a_file_of_roots_it_did_not_make() {
    let dir = Scratch::new("left-by-another");
    let home = dir.path().join("home");
    let outside = dir.path().join("outside");
    assert!(std::fs::create_dir(&home).is_ok());
    assert!(std::fs::write(&outside, "roots").is_ok());
    let left = home.join("outbound.log");
    assert!(std::fs::hard_link(&outside, &left).is_ok());
    assert!(std::fs::remove_file(&outside).is_ok());
    let before = owned(&left);
    assert!(write_shared(&home.join("ours"), b"ours").is_ok());
    assert!(std::fs::write(home.join("theirs"), "theirs").is_ok());
    let as_root = given_to_the_operator(&home);
    given_to_the_operator(&home.join("theirs"));

    let refused = opened(&left, OWNER_FILE, true).err();
    assert_eq!(refused.is_some(), as_root, "{refused:?}");
    let placed = super::super::created(&left, &home, OWNER_FILE);
    assert_eq!(placed.is_err(), as_root, "{placed:?}");
    assert_eq!(owned(&left), before);

    for name in ["ours", "theirs"] {
        assert!(opened(&home.join(name), OWNER_FILE, true).is_ok(), "{name}");
    }
    assert_eq!(
        owned(&home.join("ours")).map(|(uid, gid, _)| (uid, gid) == OPERATOR),
        Some(as_root)
    );
}

/// Run by root, a second name anybody could have given a file in a directory of root's that
/// everybody writes to is refused, whether or not each keeps their own names there.
#[test]
fn root_writes_no_file_with_a_second_name_in_a_directory_everybody_writes_to() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = Scratch::new("second-name-open");
    let outside = dir.path().join("outside");
    assert!(std::fs::write(&outside, "roots").is_ok());
    let as_root = owned(&outside).is_some_and(|(uid, _, _)| uid == 0);
    for (name, mode) in [("open", 0o777), ("sticky", 0o1777), ("closed", 0o755)] {
        let shared = dir.path().join(name);
        assert!(std::fs::create_dir(&shared).is_ok());
        let permissions = std::fs::Permissions::from_mode(mode);
        assert!(std::fs::set_permissions(&shared, permissions).is_ok());
        let second = shared.join("outbound.log");
        assert!(std::fs::hard_link(&outside, &second).is_ok());

        assert_eq!(
            opened(&second, OWNER_FILE, true).is_ok(),
            !as_root,
            "{name}"
        );
        assert_eq!(write_shared(&second, b"ours").is_ok(), !as_root, "{name}");
        let placed = super::super::created(&second, &shared, OWNER_FILE);
        assert_eq!(placed.is_ok(), !as_root, "{name}");
    }
    let held = std::fs::read_to_string(&outside).ok();
    assert_eq!(
        held.as_deref(),
        Some(if as_root { "roots" } else { "ours" })
    );
}

/// `at` given to the operator where root runs this, and whether root does.
fn given_to_the_operator(at: &Path) -> bool {
    let as_root = owned(at).is_some_and(|(uid, _, _)| uid == 0);
    if as_root {
        let given = std::os::unix::fs::chown(at, Some(OPERATOR.0), Some(OPERATOR.1));
        assert!(given.is_ok());
    }
    as_root
}

/// A link is refused at the name written to whoever writes, and one on the way to it where root
/// writes in a directory of the operator's: every call that makes or writes at a path refuses
/// it, and nothing is made where it leads.
#[test]
fn root_is_led_nowhere_by_a_link_in_a_directory_of_somebody_elses() {
    let dir = Scratch::new("led");
    let home = dir.path().join("home");
    let outside = dir.path().join("outside");
    assert!(std::fs::create_dir(&home).is_ok());
    assert!(std::fs::create_dir(&outside).is_ok());
    assert!(std::fs::write(outside.join("held"), "roots").is_ok());
    let as_root = given_to_the_operator(&home);
    assert!(symlink(&outside, home.join("way")).is_ok());
    assert!(symlink(outside.join("held"), home.join("last")).is_ok());

    assert!(write_shared(&home.join("last"), b"ours").is_err());
    let way = home.join("way");
    for done in [
        write_shared(&way.join("held"), b"ours"),
        write_owner_only(&way.join("whole"), b"ours"),
        created(&way.join("new"), OWNER_FILE).map(drop),
        opened(&way.join("opened"), OWNER_FILE, true).map(drop),
        directory(&way.join("one"), false, 0o700),
        directory(&way.join("two/three"), true, 0o700),
    ] {
        assert_eq!(done.is_ok(), !as_root, "{done:?}");
    }

    if as_root {
        let left = std::fs::read_dir(&outside).map(Iterator::count);
        assert_eq!(left.ok(), Some(1));
        let held = std::fs::read_to_string(outside.join("held"));
        assert_eq!(held.ok().as_deref(), Some("roots"));
    }
}

/// Beneath a directory of lemonfiber's own nobody follows a link on the way, and the directory
/// itself is reached through the one its operator made.
#[test]
fn nothing_beneath_a_directory_of_lemonfibers_is_reached_through_a_link() {
    let dir = Scratch::new("settled-way");
    let (real, named) = (dir.path().join("real"), dir.path().join("named"));
    let outside = dir.path().join("outside");
    assert!(std::fs::create_dir(&real).is_ok() && std::fs::create_dir(&outside).is_ok());
    assert!(symlink(&real, &named).is_ok());
    crate::fs::settle_root(&named);
    assert!(symlink(&outside, real.join("way")).is_ok());

    assert!(write_shared(&named.join("plain"), b"ours").is_ok());
    assert!(real.join("plain").is_file());
    let way = named.join("way");
    for done in [
        write_shared(&way.join("shared"), b"ours"),
        write_owner_only(&way.join("whole"), b"ours"),
        created(&way.join("new"), OWNER_FILE).map(drop),
        opened(&way.join("opened"), OWNER_FILE, true).map(drop),
        directory(&way.join("one"), true, 0o700),
        directory(&way, true, 0o700),
    ] {
        assert!(done.is_err());
    }
    let left = std::fs::read_dir(&outside).map(Iterator::count);
    assert_eq!(left.ok(), Some(0));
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

/// Run by root, a tree is given whole with a link in it itself, and one that holds a second name
/// of a file elsewhere is refused with its directory still root's: a directory goes last, when
/// nobody else could change what it holds any more.
#[test]
fn root_gives_a_directory_away_only_once_all_it_holds_is_given() {
    let dir = Scratch::new("given-last");
    let (lent, outside) = (dir.path().join("lent"), dir.path().join("outside"));
    if owned(dir.path()).is_none_or(|(uid, _, _)| uid != 0) {
        return;
    }
    assert!(std::fs::create_dir_all(lent.join("deeper")).is_ok());
    assert!(std::fs::write(lent.join("deeper/file"), "lent").is_ok());
    assert!(std::fs::write(&outside, "roots").is_ok());
    assert!(symlink(&outside, lent.join("link")).is_ok());
    let whose = |at: &Path| owned(at).map(|(uid, gid, _)| (uid, gid));
    assert!(std::fs::hard_link(&outside, lent.join("second")).is_ok());

    assert!(given_over(&lent, OPERATOR.0, OPERATOR.1).is_err());
    assert_eq!([whose(&lent), whose(&outside)], [Some((0, 0)); 2]);

    assert!(std::fs::remove_file(lent.join("second")).is_ok());
    assert!(given_over(&lent, OPERATOR.0, OPERATOR.1).is_ok());
    for given in ["", "deeper", "deeper/file", "link"] {
        assert_eq!(whose(&lent.join(given)), Some(OPERATOR), "{given}");
    }
    assert_eq!(whose(&outside), Some((0, 0)));
    assert!(given_over(&lent.join("link"), 0, 0).is_err());
}

/// A file that could not be given to whoever it is for is taken away again, and one that was
/// stays.
#[test]
fn a_file_that_cannot_be_given_away_does_not_stay() {
    let dir = Scratch::new("ungiven");
    let here = reached(dir.path(), None);
    let here = here.unwrap_or_else(|why| unreachable!("the directory was just made: {why}"));
    let (at, name) = (dir.path().join("made"), std::ffi::OsStr::new("made"));
    assert!(std::fs::write(&at, "ours").is_ok());

    assert_eq!(or_gone(&here, name, Ok(())), Ok(()));
    assert!(at.exists());
    let refused = Err(rustix::io::Errno::PERM);
    assert_eq!(or_gone(&here, name, refused), refused);
    assert!(!at.exists());
}

/// Run by root, a directory of lemonfiber's own that was given away is gone into as its new
/// owner's, and what is made in it is theirs.
#[test]
fn a_directory_of_lemonfibers_given_away_is_its_new_owners() {
    let dir = Scratch::new("given-own");
    if owned(dir.path()).is_none_or(|(uid, _, _)| uid != 0) {
        return;
    }
    let own = dir.path().join("own");
    assert!(std::fs::create_dir(&own).is_ok());
    settle_root(&own);

    assert!(given_over(&own, OPERATOR.0, OPERATOR.1).is_ok());

    let made = own.join("made");
    assert!(created(&made, OWNER_FILE).is_ok());
    let whose = owned(&made).map(|(uid, gid, _)| (uid, gid));
    assert_eq!(whose, Some(OPERATOR));
}
