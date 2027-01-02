use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use lemonfiber_fixtures::scratch::Scratch;

use super::super::super::super::putting_back::{Left, Reversal};
#[cfg(unix)]
use super::UNREMOVED;
use super::{
    Emptied, LINKED, UNREAD, UNTOLD, USED, Using, judged, lexically_within, naming, removed, taken,
    topmost,
};

/// What uses nothing but `services` and the engine's `containers`.
fn using(services: &[&str], containers: &[&str]) -> Using {
    let set = |of: &[&str]| -> Option<BTreeSet<String>> {
        Some(of.iter().map(|one| (*one).to_owned()).collect())
    };
    Using {
        services: set(services),
        containers: set(containers),
    }
}

/// A stack beneath `scratch` whose service `service` has a configuration directory
/// holding a file.
fn configured(scratch: &Scratch, service: &str) -> (PathBuf, PathBuf) {
    let stack = scratch.path().join("stack");
    let config = stack.join("config").join(service);
    assert!(std::fs::create_dir_all(&config).is_ok());
    assert!(std::fs::write(config.join("written.db"), "x").is_ok());
    (stack, config)
}

#[test]
fn a_directory_nothing_else_uses_may_go_and_goes_with_what_it_holds() {
    let scratch = Scratch::new("emptied-free");
    let (stack, config) = configured(&scratch, "kiosk");
    assert!(std::fs::create_dir_all(config.join("deeper")).is_ok());

    assert_eq!(judged(&using(&[], &[]), &stack, &config, "kiosk"), Ok(()));
    assert_eq!(removed(&config), Ok(()));
    assert!(!config.exists());
}

#[test]
fn a_directory_another_service_uses_or_runs_from_is_left() {
    let scratch = Scratch::new("emptied-shared");
    let (stack, config) = configured(&scratch, "kiosk");

    assert_eq!(
        judged(&using(&["kiosk"], &[]), &stack, &config, "kiosk"),
        Err(USED)
    );
    assert_eq!(
        judged(&using(&[], &["kiosk"]), &stack, &config, "kiosk"),
        Err(USED)
    );
    let unread = Using {
        services: None,
        containers: Some(BTreeSet::new()),
    };
    assert_eq!(judged(&unread, &stack, &config, "kiosk"), Err(UNTOLD));
    assert!(config.join("written.db").exists());
}

/// `at` made a link to `to`, where the platform makes links.
fn linked(to: &Path, at: &Path) -> bool {
    lemonfiber_platform::fs::link_directory(to, at).is_ok()
}

#[test]
fn a_link_out_of_the_directory_or_on_the_way_to_it_is_never_followed() {
    let scratch = Scratch::new("emptied-linked");
    let (stack, config) = configured(&scratch, "kiosk");
    let outside = scratch.path().join("outside");
    assert!(std::fs::create_dir_all(&outside).is_ok());
    assert!(std::fs::write(outside.join("theirs.db"), "y").is_ok());
    if !linked(&outside, &config.join("away")) {
        return;
    }

    assert_eq!(
        judged(&using(&[], &[]), &stack, &config, "kiosk"),
        Err(LINKED)
    );
    assert_eq!(removed(&config), Ok(()));
    assert!(outside.join("theirs.db").exists());

    let along = stack.join("config").join("linked");
    assert!(linked(&outside, &along));
    assert_eq!(
        judged(&using(&[], &[]), &stack, &along, "linked"),
        Err(LINKED)
    );
    assert!(outside.join("theirs.db").exists());
}

#[test]
fn a_link_that_stays_inside_the_directory_is_taken_as_the_link_alone() {
    let scratch = Scratch::new("emptied-inward");
    let (stack, config) = configured(&scratch, "kiosk");
    let inner = config.join("inner");
    assert!(std::fs::create_dir_all(&inner).is_ok());
    if !linked(&inner, &config.join("again")) {
        return;
    }

    assert_eq!(judged(&using(&[], &[]), &stack, &config, "kiosk"), Ok(()));
    assert_eq!(removed(&config), Ok(()));
    assert!(!config.exists());
}

#[test]
fn a_directory_that_cannot_be_read_is_left() {
    let scratch = Scratch::new("emptied-unread");
    let stack = scratch.path().join("stack");
    let missing = stack.join("config").join("gone");
    assert!(std::fs::create_dir_all(&stack).is_ok());

    assert_eq!(
        judged(&using(&[], &[]), &stack, &missing, "gone"),
        Err(UNREAD)
    );
    assert_eq!(super::leads_out(&missing, &missing), Err(()));
    assert_eq!(removed(&missing), Err(()));
}

#[test]
fn a_path_is_within_a_root_by_name_alone() {
    let root = Path::new("/stack/config/kiosk");
    assert!(lexically_within(
        root,
        Path::new("/stack/config/kiosk/a/../b")
    ));
    assert!(!lexically_within(
        root,
        Path::new("/stack/config/kiosk/../other")
    ));
    assert!(!lexically_within(root, Path::new("/etc/passwd")));
    assert!(!lexically_within(root, Path::new("../../..")));
    assert!(lexically_within(
        Path::new("config"),
        Path::new("./config/kiosk")
    ));
}

#[test]
fn a_directory_inside_another_one_taken_is_taken_with_it() {
    let parent = PathBuf::from("/stack/mounts/kiosk");
    let child = parent.join("books");
    let other = PathBuf::from("/stack/config/kiosk");

    let kept = topmost(vec![
        (child, "kiosk"),
        (parent.clone(), "kiosk"),
        (other.clone(), "kiosk"),
    ]);

    assert_eq!(kept, vec![(parent, "kiosk"), (other, "kiosk")]);
}

#[test]
fn the_account_names_each_directory_taken_and_each_left_once() {
    let still = |target: &str| Left {
        target: target.to_owned(),
        because: "it still holds something this run did not put there".to_owned(),
    };
    let mut back = Reversal {
        left: vec![still("/s/config/kiosk"), still("/s/config/other")],
        ..Reversal::default()
    };
    Emptied {
        removed: vec!["/s/config/kiosk".to_owned()],
        left: vec![super::left("/s/config/other".to_owned(), USED)],
    }
    .into(&mut back);

    assert_eq!(
        back.left
            .iter()
            .map(|one| (one.target.as_str(), one.because.as_str()))
            .collect::<Vec<_>>(),
        [("/s/config/other", USED)]
    );
    assert_eq!(
        naming(&back),
        " The directories it made were removed with what its containers wrote into them: \
         /s/config/kiosk."
    );
    assert!(super::super::super::left_behind(&back).contains("/s/config/kiosk"));
    assert_eq!(naming(&Reversal::default()), "");
}

#[test]
fn a_link_out_of_a_directory_deeper_inside_is_never_followed() {
    let scratch = Scratch::new("emptied-deeper-link");
    let (stack, config) = configured(&scratch, "kiosk");
    let deeper = config.join("deeper");
    let outside = scratch.path().join("outside");
    assert!(std::fs::create_dir_all(&deeper).is_ok());
    assert!(std::fs::create_dir_all(&outside).is_ok());
    if !linked(&outside, &deeper.join("away")) {
        return;
    }

    assert_eq!(
        taken(&using(&[], &[]), &stack, &config, "kiosk"),
        Err(LINKED)
    );
    assert!(config.join("written.db").exists());
}

#[test]
fn a_path_not_reached_by_plain_steps_beneath_the_stack_is_left() {
    let scratch = Scratch::new("emptied-steps");
    let (stack, config) = configured(&scratch, "kiosk");
    let around = stack.join("config").join("..").join("config").join("kiosk");

    assert_eq!(
        judged(&using(&[], &[]), &stack, &around, "kiosk"),
        Err(LINKED)
    );
    assert_eq!(
        judged(
            &using(&[], &[]),
            &scratch.path().join("elsewhere"),
            &config,
            "kiosk"
        ),
        Err(LINKED)
    );
    assert!(config.join("written.db").exists());
}

#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_emptied_in_full_is_said_left() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("emptied-stuck");
    let (stack, config) = configured(&scratch, "kiosk");
    let held = config.join("stuck");
    assert!(std::fs::create_dir_all(&held).is_ok());
    assert!(std::fs::write(held.join("held.db"), "z").is_ok());
    let locked = std::fs::Permissions::from_mode(0o500);
    assert!(std::fs::set_permissions(&held, locked).is_ok());

    let outcome = taken(&using(&[], &[]), &stack, &config, "kiosk");

    let open = std::fs::Permissions::from_mode(0o700);
    assert!(std::fs::set_permissions(&held, open).is_ok());
    assert_eq!(outcome, Err(UNREMOVED));
    assert!(held.join("held.db").exists());
}

#[cfg(unix)]
#[test]
fn a_directory_whose_contents_cannot_be_read_is_left() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("emptied-unlisted");
    let (stack, config) = configured(&scratch, "kiosk");
    assert!(std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o300)).is_ok());

    let outcome = judged(&using(&[], &[]), &stack, &config, "kiosk");

    assert!(std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o700)).is_ok());
    assert_eq!(outcome, Err(UNREAD));
    assert!(config.join("written.db").exists());
}

#[test]
fn a_directory_people_put_things_in_is_left_with_every_one_above_and_beneath_it() {
    let library = std::path::PathBuf::from("/srv/stack/mounts/books/library");
    let spared = [library.clone()];

    for (at, came_to) in [
        ("/srv/stack/mounts/books", Err(super::SPARED)),
        ("/srv/stack/mounts/books/library", Err(super::SPARED)),
        ("/srv/stack/mounts/books/library/Author", Err(super::SPARED)),
        ("/srv/stack/mounts/books/cache", Ok(())),
    ] {
        let at = std::path::Path::new(at);
        assert_eq!(super::unspared(at, Some(&spared)), came_to, "{at:?}");
    }
    assert_eq!(super::unspared(&library, None), Err(super::UNMARKED));
}
