use std::path::{Path, PathBuf};

use lemonfiber_fixtures::scratch::Scratch;

use super::{switch, Found, Place, RECORD};

/// The moment everything here is set aside at.
const TIME: u64 = 7;

/// `text` in the file at `path`, with each directory above it.
fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

/// A place called `name` beneath `scratch` that holds the old files, with the new ones staged.
fn place(scratch: &Scratch, name: &str, mounted: bool) -> Place {
    let place = Place::new(scratch.path().join(name), mounted);
    write(&place.at().join("both"), "old");
    write(&place.at().join("before/deep"), "old");
    write(&place.staged().join("both"), "new");
    write(&place.staged().join("after"), "new");
    place
}

/// Every file beneath `directory` with what it holds, by path.
fn holds(directory: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut left = vec![directory.to_path_buf()];
    while let Some(next) = left.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                left.push(path);
                continue;
            }
            let name = path.strip_prefix(directory).unwrap_or(&path);
            let name = name
                .components()
                .map(|part| part.as_os_str().to_string_lossy());
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            found.push((name.collect::<Vec<_>>().join("/"), text));
        }
    }
    found.sort();
    found
}

/// The files a place holds before a switch.
fn old() -> Vec<(String, String)> {
    [("before/deep", "old"), ("both", "old")]
        .map(|(name, text)| (name.to_owned(), text.to_owned()))
        .to_vec()
}

/// The files a place holds after one.
fn new() -> Vec<(String, String)> {
    [("after", "new"), ("both", "new")]
        .map(|(name, text)| (name.to_owned(), text.to_owned()))
        .to_vec()
}

/// What `place` holds that is not lemonfiber's own.
fn held(place: &Place) -> Vec<(String, String)> {
    let ours = |name: &str| name.starts_with('.');
    holds(place.at())
        .into_iter()
        .filter(|(name, _)| !ours(name))
        .collect()
}

#[test]
fn every_place_is_switched_and_what_was_there_is_let_go() {
    let scratch = Scratch::named("switched");
    let places = [place(&scratch, "one", false), place(&scratch, "two", true)];

    let switched = switch(places.to_vec());

    for place in &places {
        assert_eq!(held(place), new());
    }
    let let_go = switched
        .ok()
        .and_then(|switched| switched.settle(TIME).ok());
    let discarded = [
        scratch.path().join("one.discarded-7"),
        scratch.path().join("two/.discarded-7"),
    ];
    assert_eq!(let_go.as_deref(), Some(discarded.as_slice()));
    for directory in &discarded {
        assert_eq!(holds(directory), old());
    }
    assert!(!places.iter().any(|place| place.staged().exists()));
    assert_eq!(
        Place::found(&places, TIME).ok(),
        Some(Found {
            kept: Vec::new(),
            discarded: discarded.to_vec()
        })
    );
}

#[test]
fn a_switch_taken_back_leaves_each_place_as_it_was() {
    let scratch = Scratch::named("taken-back");
    let places = [place(&scratch, "one", false), place(&scratch, "two", true)];

    let astray = switch(places.to_vec()).map(super::Switched::back);

    assert_eq!(astray.ok(), Some(Vec::new()));
    for place in &places {
        assert_eq!(held(place), old());
        assert_eq!(holds(&place.staged()), new());
    }
    assert!(!scratch.path().join("two").join(RECORD).exists());
}

#[test]
fn a_place_that_is_not_there_is_made_and_taken_away_again() {
    let scratch = Scratch::named("not-there");
    let place = Place::new(scratch.path().join("one"), false);
    write(&place.staged().join("after"), "new");

    let Ok(switched) = switch(vec![place.clone()]) else {
        unreachable!("the staged copy goes where nothing is")
    };
    assert_eq!(held(&place).len(), 1);
    assert_eq!(switched.back(), Vec::new());

    assert!(!place.at().exists());
    assert!(switch(vec![place.clone()])
        .ok()
        .and_then(|switched| switched.settle(TIME).ok())
        .is_some_and(|let_go| let_go.is_empty()));
    assert!(place.at().exists());
}

#[test]
fn one_place_that_cannot_be_switched_leaves_every_place_as_it_was() {
    let scratch = Scratch::named("one-cannot");
    for mounted in [false, true] {
        let first = place(&scratch, &format!("first-{mounted}"), mounted);
        let second = Place::new(scratch.path().join(format!("second-{mounted}")), false);
        write(&second.at().join("both"), "old");

        let refused = switch(vec![first.clone(), second.clone()]).err();

        assert!(refused.is_some_and(|refused| refused.at == second.at()
            && refused.astray.is_empty()
            && refused.why.kind() == std::io::ErrorKind::NotFound));
        assert_eq!(held(&first), old());
        assert_eq!(holds(second.at()).len(), 1);
    }
}

#[test]
fn what_will_not_go_back_is_answered_as_where_it_lies_and_where_it_belongs() {
    let scratch = Scratch::named("astray");
    let place = place(&scratch, "one", false);
    let Ok(switched) = switch(vec![place.clone()]) else {
        unreachable!("both are there")
    };
    assert!(std::fs::remove_dir_all(scratch.path().join("one.replaced")).is_ok());

    let astray = switched.back();

    assert_eq!(
        astray,
        [(
            scratch.path().join("one.replaced"),
            place.at().to_path_buf()
        )]
    );
}

/// Cut off after any number of its renames, a switch of an ordinary directory leaves the old
/// files in their place, or the new ones with the old ones kept and named.
#[test]
fn a_switch_cut_off_between_any_two_renames_loses_nothing() {
    for made in 0..=2 {
        let scratch = Scratch::named(&format!("cut-off-{made}"));
        let place = place(&scratch, "one", false);
        let renames = place.renames().unwrap_or_default();
        assert_eq!(renames.len(), 2);
        for rename in renames.iter().take(made) {
            assert!(std::fs::rename(&rename.0, &rename.1).is_ok());
        }

        let after = Place::found(std::slice::from_ref(&place), TIME).unwrap_or_default();

        if made == 2 {
            let kept = scratch.path().join("one.kept-7");
            assert_eq!(held(&place), new());
            assert_eq!(holds(&kept), old());
            assert_eq!(after.kept, std::slice::from_ref(&kept));
            assert_eq!(place.kept().ok(), Some(vec![kept]));
            assert_eq!(after.discarded, Vec::<PathBuf>::new());
        } else {
            let discarded = scratch.path().join("one.discarded-7");
            assert_eq!(held(&place), old());
            assert_eq!(holds(&discarded), new());
            assert_eq!(after.discarded, [discarded]);
            assert_eq!(after.kept, Vec::<PathBuf>::new());
        }
        assert!(!place.staged().exists());
        assert!(!scratch.path().join("one.replaced").exists());
    }
}

/// Inside a mount point the record says how to go back from any rename, and going back can
/// itself be cut off and done again.
#[test]
fn a_switch_inside_a_mount_point_cut_off_anywhere_goes_back() {
    for made in 0..=4 {
        let scratch = Scratch::named(&format!("cut-off-inside-{made}"));
        let place = place(&scratch, "one", true);
        let renames = place.renames().unwrap_or_default();
        assert_eq!(renames.len(), 4);
        for rename in renames.iter().take(made) {
            assert!(std::fs::rename(&rename.0, &rename.1).is_ok());
        }

        for _ in 0..2 {
            let after = Place::found(std::slice::from_ref(&place), TIME).unwrap_or_default();
            assert_eq!(held(&place), old(), "{made}");
            assert_eq!(after.kept, Vec::<PathBuf>::new());
            let discarded = place.at().join(".discarded-7");
            assert_eq!(holds(&discarded), new());
            assert_eq!(after.discarded, [discarded]);
        }
        assert!(!place.at().join(RECORD).exists());
        assert!(!place.at().join(".replaced").exists());
    }
}

#[test]
fn a_record_cut_off_while_it_was_written_moved_nothing() {
    let scratch = Scratch::named("half-a-record");
    let place = place(&scratch, "one", true);
    assert!(std::fs::create_dir(place.at().join(".replaced")).is_ok());
    write(&place.at().join(RECORD), "{\"before\":[");

    assert!(Place::found(std::slice::from_ref(&place), TIME).is_ok());

    assert_eq!(held(&place), old());
    assert!(!place.at().join(RECORD).exists());
}

#[test]
fn what_was_replaced_inside_a_mount_point_with_no_record_is_kept() {
    let scratch = Scratch::named("no-record");
    let place = place(&scratch, "one", true);
    write(&place.at().join(".replaced/before"), "older");

    let after = Place::found(std::slice::from_ref(&place), TIME).unwrap_or_default();

    assert_eq!(after.kept, [place.at().join(".kept-7")]);
    assert_eq!(held(&place), old());
}

#[test]
fn what_is_set_aside_at_one_moment_twice_overwrites_nothing() {
    let scratch = Scratch::named("set-aside-twice");
    let place = Place::new(scratch.path().join("one"), false);
    for text in ["first", "second", "third"] {
        write(&place.staged().join("file"), text);
        assert!(Place::found(std::slice::from_ref(&place), TIME).is_ok());
    }

    let after = Place::found(std::slice::from_ref(&place), TIME).unwrap_or_default();

    let names = ["one.discarded-7", "one.discarded-7-2", "one.discarded-7-3"];
    assert_eq!(after.discarded, names.map(|name| scratch.path().join(name)));
}

#[test]
fn a_place_that_cannot_be_read_is_an_error() {
    let scratch = Scratch::named("unread-place");
    let inside = Place::new(scratch.path().join("one"), true);
    assert!(std::fs::create_dir_all(inside.at().join(RECORD)).is_ok());

    assert!(inside.recorded().is_err());
    assert!(Place::found(&[inside], TIME).is_err());
    let missing = Place::new(scratch.path().join("nowhere/one"), false);
    assert!(missing.kept().is_ok_and(|kept| kept.is_empty()));
    let file = scratch.path().join("a-file");
    assert!(std::fs::write(&file, "in the way").is_ok());
    assert!(Place::new(file.join("one"), false).kept().is_err());
    let nameless = Place::new(PathBuf::from("/"), false);
    assert!(nameless.every("").is_ok());
}

#[test]
fn only_the_names_a_switch_gives_are_ours() {
    for ours in [
        "sonarr.restoring",
        "sonarr.replaced",
        "sonarr.kept-7",
        "sonarr.discarded-7-2",
        ".restoring",
        RECORD,
    ] {
        assert!(Place::is_ours(ours), "{ours}");
    }
    for theirs in [
        "sonarr",
        "restoring",
        "notes.kept-safe",
        "sonarr.db",
        "kept-7",
    ] {
        assert!(!Place::is_ours(theirs), "{theirs}");
    }
}

#[cfg(unix)]
#[test]
fn the_directory_a_link_leads_to_is_what_is_switched() {
    let scratch = Scratch::new("switched-link");
    let elsewhere = scratch.path().join("elsewhere");
    assert!(std::fs::create_dir(&elsewhere).is_ok());
    let link = scratch.path().join("sonarr");
    assert!(std::os::unix::fs::symlink(&elsewhere, &link).is_ok());

    let led = Place::of(&link);

    assert_eq!(Some(led.at().to_path_buf()), elsewhere.canonicalize().ok());
    assert!(!led.is_within());
    assert_eq!(Place::of(&elsewhere).at(), elsewhere);
}

/// A copy beneath `scratch` of one entry that is there and one that is not, to go into a
/// directory that keeps another.
fn merging(scratch: &Scratch) -> Place {
    let place = Place::merged(scratch.path().join("config"));
    write(&place.at().join("both"), "old");
    write(&place.at().join("theirs"), "kept");
    write(&place.staged().join("both"), "new");
    write(&place.staged().join("after"), "new");
    place
}

#[test]
fn a_merged_copy_replaces_what_it_holds_and_leaves_the_rest() {
    let scratch = Scratch::new("switched-merged");
    let place = merging(&scratch);
    let theirs = ("theirs".to_owned(), "kept".to_owned());

    let switched = switch(vec![place.clone()]);

    let Ok(switched) = switched else {
        unreachable!("nothing stands in its way: {switched:?}")
    };
    assert!(switched.settle(TIME).is_ok_and(|let_go| let_go
        .iter()
        .all(|gone| std::fs::remove_dir_all(gone).is_ok())));
    let expected = [new(), vec![theirs]].concat();
    assert_eq!(holds(place.at()), expected);
}

#[test]
fn a_merged_copy_that_is_put_back_or_cut_off_leaves_what_was_there() {
    let before = [("both", "old"), ("theirs", "kept")]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    for is_cut_off in [false, true] {
        let scratch = Scratch::new(&format!("switched-merged-back-{is_cut_off}"));
        let place = merging(&scratch);
        let Ok(switched) = switch(vec![place.clone()]) else {
            unreachable!("nothing stands in its way")
        };
        if is_cut_off {
            drop(switched);
        } else {
            assert_eq!(switched.back(), Vec::new());
        }

        let left = Place::found(std::slice::from_ref(&place), TIME);

        let Ok(left) = left else {
            unreachable!("what was left is put right: {left:?}")
        };
        assert_eq!(left.kept, Vec::<PathBuf>::new());
        for gone in left.discarded {
            assert!(std::fs::remove_dir_all(gone).is_ok());
        }
        assert_eq!(holds(place.at()), before, "{is_cut_off}");
    }
}

/// A directory that is not there holds nothing an act left, and its copy goes to it.
#[test]
fn a_copy_goes_to_a_directory_that_was_not_there() {
    let scratch = Scratch::named("switched-to-nothing");
    let at = scratch.path().join("above/one");
    for place in [
        Place::new(at.clone(), false),
        Place::new(at.clone(), true),
        Place::merged(at.clone()),
    ] {
        let found = Place::found(std::slice::from_ref(&place), TIME);
        assert_eq!(found.ok(), Some(Found::default()), "{place:?}");
        write(&place.staged().join("after"), "new");

        let switched = switch(vec![place.clone()]);

        assert!(
            switched.is_ok_and(|switched| switched.settle(TIME).is_ok()),
            "{place:?}"
        );
        assert_eq!(held(&place), [("after".to_owned(), "new".to_owned())]);
        assert!(std::fs::remove_dir_all(scratch.path().join("above")).is_ok());
    }
}

/// A directory with nothing in it that an earlier switch left is taken away, and one settled
/// twice has nothing left to let go of.
#[test]
fn what_is_left_empty_goes_and_settling_again_changes_nothing() {
    let scratch = Scratch::named("switched-empty");
    let place = place(&scratch, "one", true);
    assert!(std::fs::create_dir(place.replaced()).is_ok());
    assert!(std::fs::remove_dir_all(place.staged()).is_ok());

    let found = Place::found(std::slice::from_ref(&place), TIME);

    assert_eq!(found.ok(), Some(Found::default()));
    assert!(!place.replaced().exists());
    assert_eq!(held(&place), old());
    let again = super::settled(std::slice::from_ref(&place), TIME);
    assert_eq!(again.ok(), Some(Vec::new()));
}

#[test]
fn a_place_that_is_no_path_is_kept_as_it_was_given() {
    assert_eq!(Place::of(Path::new("")).at(), Path::new(""));
}

#[test]
fn a_switch_that_was_not_made_says_where_and_why() {
    let refused = super::Unswitched {
        at: PathBuf::from("/s/sonarr"),
        why: std::io::Error::other("busy"),
        astray: Vec::new(),
    };

    assert_eq!(refused.to_string(), "/s/sonarr: busy");
}
