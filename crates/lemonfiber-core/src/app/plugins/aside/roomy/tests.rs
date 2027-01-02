use std::path::Path;

use super::{disk, is_one};

#[test]
fn two_disks_are_told_apart_and_one_nobody_knows_is_taken_for_the_same() {
    assert!(is_one(Some(1), Some(1)));
    assert!(!is_one(Some(1), Some(2)));
    assert!(is_one(None, Some(2)) && is_one(Some(1), None));
}

/// What is not there yet is on the disk of the directory it will be made in.
#[test]
fn a_directory_not_made_yet_is_on_the_disk_of_the_one_above_it() {
    let here = std::env::temp_dir();
    assert_eq!(disk(&here.join("not/made/yet")), disk(&here));
    assert_eq!(disk(Path::new("")), None);
}
