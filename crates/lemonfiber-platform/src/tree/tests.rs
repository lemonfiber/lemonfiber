use std::fs;

use super::copied;
use crate::fs::link_directory;
use crate::scratch::Scratch;

#[test]
fn everything_in_it_is_copied_and_the_original_stays() {
    let scratch = Scratch::new("tree-copied");
    let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
    assert!(fs::create_dir_all(from.join("db/empty")).is_ok());
    assert!(fs::write(from.join("db/kept"), "state").is_ok());

    assert!(copied(&from, &to).is_ok());

    for at in [&from, &to] {
        assert_eq!(
            fs::read_to_string(at.join("db/kept")).ok().as_deref(),
            Some("state")
        );
        assert!(at.join("db/empty").is_dir());
    }
}

#[test]
fn what_one_may_not_write_is_copied_as_such() {
    let scratch = Scratch::new("tree-kept");
    let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
    assert!(fs::write(&from, "state").is_ok());
    let permissions = |at: &std::path::Path| fs::metadata(at).map(|found| found.permissions());
    let shut = permissions(&from).map(|mut held| {
        held.set_readonly(true);
        held
    });
    assert!(shut.is_ok_and(|shut| fs::set_permissions(&from, shut).is_ok()));

    assert!(copied(&from, &to).is_ok());

    assert!(permissions(&to).is_ok_and(|held| held.readonly()));
}

#[test]
fn nothing_is_copied_over_a_directory_that_stands_there() {
    let scratch = Scratch::new("tree-over");
    let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
    assert!(fs::create_dir_all(&from).is_ok() && fs::create_dir_all(&to).is_ok());

    assert!(copied(&from, &to).is_err());
}

/// What a link points at is never read, wherever in the tree the link stands.
#[test]
fn a_link_is_refused_and_not_followed() {
    let scratch = Scratch::new("tree-linked");
    let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
    let secret = scratch.path().join("elsewhere");
    assert!(fs::create_dir_all(&from).is_ok() && fs::create_dir_all(&secret).is_ok());
    assert!(fs::write(secret.join("secret"), "a secret").is_ok());
    if link_directory(&secret, &from.join("db")).is_err() {
        return;
    }

    assert!(copied(&from, &to).is_err());

    assert!(!to.join("db").exists());
}

#[cfg(unix)]
#[test]
fn what_is_copied_has_the_owner_of_the_original() {
    let scratch = Scratch::new("tree-owned");
    let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
    assert!(fs::write(&from, "state").is_ok());

    assert!(copied(&from, &to).is_ok());

    let owner = |at: &std::path::Path| {
        let found = fs::symlink_metadata(at).ok()?;
        crate::fs::owned(&found).map(|whose| (whose.uid, whose.gid, whose.mode))
    };
    assert!(owner(&from).is_some());
    assert_eq!(owner(&from), owner(&to));
}

#[cfg(unix)]
#[test]
fn a_socket_is_refused() {
    let scratch = Scratch::new("tree-sock");
    let (from, to) = (scratch.path().join("s"), scratch.path().join("to"));
    let bound = std::os::unix::net::UnixListener::bind(&from);
    assert!(bound.is_ok());

    assert!(copied(&from, &to).is_err());

    assert!(!to.exists());
}
