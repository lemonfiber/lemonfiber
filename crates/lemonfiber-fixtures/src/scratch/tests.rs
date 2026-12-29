use std::time::{Duration, SystemTime};

use super::{own, process, sweep, Scratch, PREFIX, STALE};

#[test]
fn a_scratch_directory_exists_while_held_and_is_gone_once_dropped() {
    let scratch = Scratch::new("held");
    let path = scratch.path().to_path_buf();
    assert!(std::fs::write(scratch.join("kept"), "x").is_ok());
    assert!(path.join("kept").is_file());

    drop(scratch);

    assert!(!path.exists());
}

#[test]
fn one_test_asking_for_one_name_twice_is_given_one_directory() {
    let first = Scratch::new("shared");
    let second = Scratch::unmade("shared");

    assert_eq!(first.path(), second.path());
}

/// Two tests are two threads of the harness's, whatever each calls its directory.
#[test]
fn two_tests_asking_for_one_name_are_given_two_directories_and_neither_empties_the_others() {
    let scratch = Scratch::new("shared-by-two");
    assert!(std::fs::write(scratch.join("kept"), "x").is_ok());

    let other = std::thread::spawn(|| {
        let scratch = Scratch::new("shared-by-two");
        (scratch.to_path_buf(), scratch.with_file_name("beside"))
    })
    .join();

    assert!(other.is_ok_and(|(other, beside)| {
        other != scratch.path() && beside != scratch.with_file_name("beside")
    }));
    assert!(scratch.join("kept").is_file());
}

#[test]
fn two_names_are_two_directories() {
    assert_ne!(Scratch::unmade("one").path(), Scratch::unmade("two").path());
}

#[test]
fn an_unmade_scratch_names_a_path_nothing_is_at_in_a_directory_that_is() {
    let scratch = Scratch::unmade("unmade");

    assert!(!scratch.exists());
    assert!(scratch.parent().is_some_and(std::path::Path::is_dir));
    assert_eq!(scratch.as_ref(), scratch.path());
}

#[test]
fn a_scratch_standing_for_a_file_keeps_the_directory_until_it_is_dropped() {
    let scratch = Scratch::new("within").within(".env");
    let root = scratch.parent().map(std::path::Path::to_path_buf);
    assert!(std::fs::write(&scratch, "KEY=value").is_ok());
    assert!(scratch.is_file());

    drop(scratch);

    assert!(root.is_some_and(|root| !root.exists()));
}

#[test]
fn a_leaked_path_is_the_scratch_s_own_and_goes_with_it() {
    let scratch = Scratch::new("leaked");
    let leaked = scratch.leaked();

    assert_eq!(leaked, scratch.path());
    drop(scratch);
    assert!(!leaked.exists());
}

#[test]
fn every_scratch_directory_sits_in_its_test_s_own_inside_its_process_s() {
    let scratch = Scratch::new("placed");

    assert_eq!(scratch.parent(), Some(own().as_path()));
    assert_eq!(own().parent(), Some(process().as_path()));
    assert!(process()
        .file_name()
        .is_some_and(|name| name.to_string_lossy() == format!("{PREFIX}{}", std::process::id())));
}

#[test]
fn the_sweep_takes_only_other_processes_stale_scratch_directories() {
    let root = Scratch::new("sweep");
    for name in ["first", "second", "own"] {
        let _ = std::fs::create_dir_all(root.join(format!("{PREFIX}{name}")));
    }
    let _ = std::fs::create_dir_all(root.join("somebody-else"));
    let own = root.join(format!("{PREFIX}own"));
    let later = SystemTime::now() + STALE + Duration::from_secs(60);

    sweep(&root, later, &own);

    assert!(!root.join(format!("{PREFIX}first")).exists());
    assert!(!root.join(format!("{PREFIX}second")).exists());
    assert!(own.exists());
    assert!(root.join("somebody-else").exists());

    let _ = std::fs::create_dir_all(root.join(format!("{PREFIX}fresh")));
    sweep(&root, SystemTime::now(), &own);
    assert!(root.join(format!("{PREFIX}fresh")).exists());
}
