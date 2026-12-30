use super::{beneath_a_root, settle_root};
use crate::scratch::Scratch;

/// A directory of lemonfiber's is where it was when it was settled, the nearest one is taken,
/// and a path beside it or back out of it is beneath none.
#[test]
fn a_path_is_told_from_the_nearest_directory_of_lemonfibers() {
    let dir = Scratch::new("settled");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let (config, stack) = (dir.path().join("config"), dir.path().join("config/stack"));
    settle_root(&config);
    settle_root(&stack);

    assert_eq!(beneath_a_root(&config), Some(real.join("config")));
    assert_eq!(
        beneath_a_root(&stack.join("one/two")),
        Some(real.join("config/stack/one/two"))
    );
    assert_eq!(beneath_a_root(&dir.path().join("beside")), None);
    assert_eq!(beneath_a_root(&config.join("../beside")), None);
}

/// A link its operator made leads to the directory once: one put there afterwards leads
/// nowhere.
#[cfg(unix)]
#[test]
fn a_link_to_the_directory_is_resolved_once() {
    use std::os::unix::fs::symlink;
    let dir = Scratch::new("settled-once");
    let (first, second) = (dir.path().join("first"), dir.path().join("second"));
    let named = dir.path().join("named");
    assert!(std::fs::create_dir(&first).is_ok() && std::fs::create_dir(&second).is_ok());
    assert!(symlink(&first, &named).is_ok());
    settle_root(&named);
    assert!(std::fs::remove_file(&named).is_ok());
    assert!(symlink(&second, &named).is_ok());
    settle_root(&named);

    let led = beneath_a_root(&named.join("file"));

    let real = std::fs::canonicalize(&first).map(|at| at.join("file"));
    assert_eq!(led, real.ok());
    assert!(crate::fs::write_shared(&named.join("file"), b"ours").is_ok());
    assert!(first.join("file").is_file());
    assert!(!second.join("file").exists());
}

/// A directory beneath one of lemonfiber's is not resolved again on its own: a link there leads
/// nowhere, though it was there before the directory was taken.
#[cfg(unix)]
#[test]
fn a_directory_beneath_another_is_never_resolved_on_its_own() {
    use std::os::unix::fs::symlink;
    let dir = Scratch::new("settled-beneath");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let (config, outside) = (real.join("config"), real.join("outside"));
    assert!(std::fs::create_dir(&config).is_ok() && std::fs::create_dir(&outside).is_ok());
    let stack = config.join("stack");
    assert!(symlink(&outside, &stack).is_ok());
    settle_root(&config);
    settle_root(&stack);

    assert_eq!(
        beneath_a_root(&stack.join("file")),
        Some(stack.join("file"))
    );
    assert!(crate::fs::write_shared(&stack.join("file"), b"ours").is_err());
    assert_eq!(
        std::fs::read_dir(&outside).map(Iterator::count).ok(),
        Some(0)
    );
}

/// A directory taken is walked to again for each thing written, through no link: one put where
/// a directory on the way was leads nowhere, and what is mounted or made there since is found.
#[cfg(unix)]
#[test]
fn a_link_put_on_the_way_to_a_directory_taken_leads_nowhere() {
    use std::os::unix::fs::symlink;
    let dir = Scratch::new("settled-swapped");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let (above, outside) = (real.join("above"), real.join("outside"));
    let own = above.join("own");
    assert!(std::fs::create_dir_all(&own).is_ok());
    assert!(std::fs::create_dir_all(outside.join("own")).is_ok());
    settle_root(&own);
    assert!(std::fs::rename(&above, real.join("moved")).is_ok());
    assert!(symlink(&outside, &above).is_ok());

    assert!(crate::fs::write_shared(&own.join("file"), b"ours").is_err());

    assert_eq!(
        std::fs::read_dir(outside.join("own"))
            .map(Iterator::count)
            .ok(),
        Some(0)
    );
    assert!(std::fs::remove_file(&above).is_ok());
    assert!(std::fs::create_dir_all(&own).is_ok());
    assert!(crate::fs::write_shared(&own.join("file"), b"ours").is_ok());
}

/// Root takes no directory a link of an ordinary user leads to where what is there is root's.
#[cfg(unix)]
#[test]
fn root_takes_no_directory_of_its_own_through_somebody_elses_link() {
    use std::os::unix::fs::{chown, lchown, symlink};
    if !rustix::process::geteuid().is_root() {
        return;
    }
    let dir = Scratch::new("settled-theirs");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let (home, roots) = (real.join("home"), real.join("roots"));
    assert!(std::fs::create_dir(&home).is_ok() && std::fs::create_dir(&roots).is_ok());
    assert!(chown(&home, Some(1000), Some(1000)).is_ok());
    let config = home.join("config");
    assert!(symlink(&roots, &config).is_ok());
    assert!(lchown(&config, Some(1000), Some(1000)).is_ok());

    settle_root(&config);

    assert_eq!(beneath_a_root(&config), None);
    assert!(crate::fs::write_shared(&config.join("file"), b"ours").is_err());
    assert_eq!(std::fs::read_dir(&roots).map(Iterator::count).ok(), Some(0));
}

/// A directory that has been there and is gone is away: nothing on the way to it is made, and
/// one that was never there is made.
#[test]
fn a_directory_that_has_gone_is_never_made_again() {
    let dir = Scratch::new("settled-gone");
    let (mounted, own) = (dir.path().join("mounted"), dir.path().join("mounted/own"));
    let later = dir.path().join("later/own");
    assert!(std::fs::create_dir_all(&own).is_ok());
    settle_root(&own);
    settle_root(&later);
    assert!(!super::vanished(&own.join("file")));
    assert!(std::fs::remove_dir_all(&mounted).is_ok());

    let made = crate::fs::shared_directory(&own.join("deep"));

    assert_eq!(
        made.err().map(|why| why.kind()),
        Some(std::io::ErrorKind::NotFound)
    );
    assert!(!mounted.exists());
    assert!(super::vanished(&own.join("file")));
    assert!(!super::vanished(&later));
    assert!(crate::fs::shared_directory(&later.join("deep")).is_ok());
}

/// Root goes into no directory that was put where its own was and belongs to somebody else, and
/// into its own again once it was given away.
#[cfg(unix)]
#[test]
fn root_goes_into_no_directory_that_changed_hands() {
    use std::os::unix::fs::chown;
    if !rustix::process::geteuid().is_root() {
        return;
    }
    let dir = Scratch::new("settled-hands");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let own = real.join("own");
    assert!(std::fs::create_dir(&own).is_ok());
    settle_root(&own);
    assert!(std::fs::rename(&own, real.join("moved")).is_ok());
    assert!(std::fs::create_dir(&own).is_ok());
    assert!(chown(&own, Some(1002), Some(1002)).is_ok());

    assert!(crate::fs::write_shared(&own.join("file"), b"ours").is_err());

    assert_eq!(std::fs::read_dir(&own).map(Iterator::count).ok(), Some(0));
    assert!(chown(&own, Some(0), Some(0)).is_ok());
    assert!(crate::fs::hand_over(&own, 1000, 1000).is_ok());
    assert!(crate::fs::write_shared(&own.join("file"), b"ours").is_ok());
}

/// A path that names nothing is taken for no directory.
#[test]
fn a_path_that_names_nothing_is_no_directory_of_lemonfibers() {
    let nothing = std::path::Path::new("");
    settle_root(nothing);

    assert_eq!(beneath_a_root(nothing), None);
}

/// A path that steps back out of what is not there stays as it is said.
#[cfg(unix)]
#[test]
fn a_path_whose_way_cannot_be_told_stays_as_it_is_said() {
    let nowhere = std::path::Path::new("/lemonfiber-is-not-here/..");

    assert_eq!(super::as_far(nowhere), nowhere);
}
