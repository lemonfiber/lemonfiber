use std::ffi::{OsStr, OsString};
use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use std::path::Path;

use rustix::io::Errno;
use rustix::process::geteuid;

use super::{entries, fresh, led, or_looked, reached, trusted, unmade, LEFT_AFTER};
use crate::scratch::Scratch;

/// The user and group a directory is given to where root runs these.
const OPERATOR: (u32, u32) = (1000, 1001);

fn opened_to(at: &Path, mode: u32) -> bool {
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode)).is_ok()
}

/// A directory that may be entered and not listed is gone through all the same.
#[test]
fn a_directory_that_may_only_be_entered_is_gone_through() {
    let dir = Scratch::new("entered");
    let (above, beneath) = (dir.path().join("above"), dir.path().join("above/beneath"));
    assert!(std::fs::create_dir_all(&beneath).is_ok());
    assert!(opened_to(&above, 0o311));

    let held = reached(&beneath, None);
    let made = reached(&above.join("made"), Some(0o700));

    assert!(opened_to(&above, 0o755));
    assert!(held.is_ok(), "{held:?}");
    assert!(made.is_ok(), "{made:?}");
}

/// A link is followed only where it belongs to whoever its directory does or is in one of
/// root's, and nobody else can put a name there.
#[test]
fn root_follows_a_link_only_root_could_have_put_there() {
    let dir = Scratch::new("trusted");
    let at = |name: &str| dir.path().join(name);
    for name in ["kept", "open", "theirs", "to"] {
        assert!(std::fs::create_dir(at(name)).is_ok());
    }
    let as_root = geteuid().is_root();
    for name in ["kept", "open", "theirs"] {
        assert!(symlink(at("to"), at(name).join("link")).is_ok());
    }
    assert!(opened_to(&at("open"), 0o777));
    if as_root {
        let (uid, gid) = OPERATOR;
        assert!(std::os::unix::fs::chown(at("theirs"), Some(uid), Some(gid)).is_ok());
    }

    for (name, follows) in [("kept", true), ("open", false), ("theirs", false)] {
        let led = reached(&at(name), None).and_then(|here| trusted(&here, OsStr::new("link")));
        let trusts = if as_root { follows } else { name != "open" };
        assert_eq!(led.is_ok(), trusts, "{name}: {led:?}");
        let through = reached(&at(name).join("link"), None);
        assert_eq!(through.is_ok(), !as_root || follows, "{name}: {through:?}");
    }
    let round = at("kept").join("round");
    assert!(symlink(&round, &round).is_ok());
    assert!(reached(&round, None).is_err());
}

/// A directory made in one of the operator's by root is the operator's from the moment it has
/// its name, is never put over what stands there, and leaves no other name behind.
#[test]
fn a_directory_is_made_whole_or_not_at_all() {
    let dir = Scratch::new("fresh");
    let as_root = geteuid().is_root();
    if as_root {
        let (uid, gid) = OPERATOR;
        assert!(std::os::unix::fs::chown(dir.path(), Some(uid), Some(gid)).is_ok());
    }
    let here = reached(dir.path(), None);
    let here = here.unwrap_or_else(|why| unreachable!("the directory was just made: {why}"));

    assert!(fresh(&here, OsStr::new("one"), 0o700).is_ok());
    assert!(fresh(&here, OsStr::new("one"), 0o700).is_err());
    assert!(symlink("/", dir.path().join("link")).is_ok());
    assert!(fresh(&here, OsStr::new("link"), 0o700).is_err());

    let made = std::fs::symlink_metadata(dir.path().join("one"));
    let whose = std::fs::symlink_metadata(dir.path()).map(|found| found.uid());
    assert_eq!(made.map(|found| found.uid()).ok(), whose.ok());
    let mut left = entries(&here).unwrap_or_default();
    left.sort();
    assert_eq!(left, ["link", "one"].map(OsString::from));
}

/// Beneath `dir`, a directory of each of `users`, theirs.
fn theirs(dir: &Path, users: &[(&str, u32)]) {
    for (name, user) in users {
        let at = dir.join(name);
        assert!(std::fs::create_dir(&at).is_ok());
        assert!(std::os::unix::fs::chown(&at, Some(*user), Some(*user)).is_ok());
    }
}

/// A link to `to` put at `at` by `user`.
fn linked(to: &Path, at: &Path, user: u32) {
    assert!(symlink(to, at).is_ok());
    assert!(std::os::unix::fs::lchown(at, Some(user), Some(user)).is_ok());
}

/// Root follows a link of somebody's only to a directory of their own, reached through nobody
/// else's, and never one a third user could have put there or changed.
#[test]
fn root_is_led_by_somebodys_link_only_to_what_is_theirs() {
    if !geteuid().is_root() {
        return;
    }
    let dir = Scratch::new("led-by");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let at = |name: &str| real.join(name);
    theirs(
        &real,
        &[("ana", 1000), ("own", 1000), ("roots", 0), ("bob", 1002)],
    );
    theirs(&at("bob"), &[("anas", 1000)]);
    theirs(&at("ana"), &[("deep", 1000)]);
    for (name, to, user) in [
        ("home", at("own"), 1000),
        ("etc", at("roots"), 1000),
        ("third", at("bob"), 1000),
        ("through", at("bob/anas"), 1000),
        ("bobs", at("own"), 1002),
        ("missing", at("own/later"), 1000),
        ("nowhere", at("roots/later"), 1000),
        ("chain", at("roots/bobs"), 1000),
    ] {
        linked(&to, &at("ana").join(name), user);
    }
    linked(&at("own"), &at("roots/bobs"), 1002);

    let found = |name: &str| led(&at("ana").join(name)).ok();

    assert_eq!(found("home"), Some(at("own")));
    assert_eq!(found("home/new"), Some(at("own/new")));
    assert_eq!(found("missing"), Some(at("own/later")));
    assert_eq!(found("deep"), Some(at("ana/deep")));
    for name in ["etc", "third", "through", "bobs", "nowhere", "chain"] {
        assert_eq!(found(name), None, "{name}");
        assert!(
            reached(&at("ana").join(name), Some(0o700)).is_err(),
            "{name}"
        );
    }
    assert!(!at("roots/later").exists());
}

/// A way steps back up as far as it is there, and one that steps back out of what is not there
/// leads nowhere.
#[test]
fn a_way_that_steps_back_up_is_followed_only_where_it_is_there() {
    let dir = Scratch::new("back-up");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    assert!(std::fs::create_dir(real.join("one")).is_ok());

    assert!(symlink("two", real.join("near")).is_ok());

    assert_eq!(led(&real.join("one/../two")).ok(), Some(real.join("two")));
    assert_eq!(led(&real.join("near")).ok(), Some(real.join("two")));
    assert!(led(&real.join("absent/../two")).is_err());
}

/// A directory that may not be written in says so of one to be made there.
#[test]
fn a_directory_that_cannot_be_made_says_why() {
    if geteuid().is_root() {
        return;
    }
    let dir = Scratch::new("unmade");
    let closed = dir.path().join("closed");
    assert!(std::fs::create_dir(&closed).is_ok());
    assert!(opened_to(&closed, 0o500));

    let made = reached(&closed.join("one"), Some(0o700));

    assert!(opened_to(&closed, 0o700));
    assert_eq!(made.err(), Some(Errno::ACCESS));
}

/// Where the volume cannot refuse to move over something, a directory is moved to its name once
/// nothing was seen there, and over nothing that was.
#[test]
fn a_volume_that_cannot_refuse_is_looked_at_first() {
    let dir = Scratch::new("looked");
    let here = reached(dir.path(), None);
    let here = here.unwrap_or_else(|why| unreachable!("the directory was just made: {why}"));
    let os = |name: &'static str| OsStr::new(name);
    for name in ["making", "stands"] {
        assert!(std::fs::create_dir(dir.path().join(name)).is_ok());
    }
    let moved = |came: Errno, name| or_looked(Err(came), &here, os("making"), os(name));

    assert_eq!(moved(Errno::INVAL, "stands"), Err(Errno::EXIST));
    assert_eq!(moved(Errno::ACCESS, "free"), Err(Errno::ACCESS));
    assert_eq!(moved(Errno::NOSYS, "free"), Ok(()));

    let mut left = entries(&here).unwrap_or_default();
    left.sort();
    assert_eq!(left, ["free", "stands"].map(OsString::from));
}

/// An empty directory a stopped run left under the name it is made by is taken away once it is
/// old, and neither one just made, nor one that holds something, nor any other is.
#[test]
fn what_a_stopped_run_was_making_is_taken_away_once_it_is_old() {
    let dir = Scratch::new("stopped");
    let here = reached(dir.path(), None);
    let here = here.unwrap_or_else(|why| unreachable!("the directory was just made: {why}"));
    let old = std::time::SystemTime::now() - LEFT_AFTER * 2;
    for (name, held, aged) in [
        (".lemonfiber-making-old", false, true),
        (".lemonfiber-making-new", false, false),
        (".lemonfiber-making-held", true, true),
        ("other", false, true),
    ] {
        let at = dir.path().join(name);
        assert!(std::fs::create_dir(&at).is_ok());
        if held {
            assert!(std::fs::write(at.join("held"), "").is_ok());
        }
        if aged {
            let changed = std::fs::File::open(&at).and_then(|at| at.set_modified(old));
            assert!(changed.is_ok(), "{changed:?}");
        }
    }

    assert!(unmade(&here).is_ok());

    let mut left = entries(&here).unwrap_or_default();
    left.sort();
    assert_eq!(
        left,
        [".lemonfiber-making-held", ".lemonfiber-making-new", "other"].map(OsString::from)
    );
}
