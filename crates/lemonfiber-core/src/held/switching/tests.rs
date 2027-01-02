use std::path::{Path, PathBuf};

use lemonfiber_fixtures::scratch::Scratch;

use super::{Found, Place, RECORD, switch};

/// The moment everything here is set aside at.
const TIME: u64 = 7;

/// `text` in the file at `path`, with each directory above it.
fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

/// Where a switch of a mount point beside `at` is recorded.
fn records(at: &Path) -> PathBuf {
    at.with_file_name("switching.json")
}

/// The directory at `at`, a mount point where `mounted`.
fn standing(at: PathBuf, mounted: bool) -> Place {
    if mounted {
        let record = records(&at);
        Place::mounted(at, Some(record))
    } else {
        Place::new(at)
    }
}

/// A place called `name` beneath `scratch` that holds the old files, with the new ones staged.
fn place(scratch: &Scratch, name: &str, mounted: bool) -> Place {
    let place = standing(scratch.path().join(name), mounted);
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
    assert!(!records(places[1].at()).exists());
}

#[test]
fn a_place_that_is_not_there_is_made_and_taken_away_again() {
    let scratch = Scratch::named("not-there");
    let place = Place::new(scratch.path().join("one"));
    write(&place.staged().join("after"), "new");

    let Ok(switched) = switch(vec![place.clone()]) else {
        unreachable!("the staged copy goes where nothing is")
    };
    assert_eq!(held(&place).len(), 1);
    assert_eq!(switched.back(), Vec::new());

    assert!(!place.at().exists());
    assert!(
        switch(vec![place.clone()])
            .ok()
            .and_then(|switched| switched.settle(TIME).ok())
            .is_some_and(|let_go| let_go.is_empty())
    );
    assert!(place.at().exists());
}

#[test]
fn one_place_that_cannot_be_switched_leaves_every_place_as_it_was() {
    let scratch = Scratch::named("one-cannot");
    for mounted in [false, true] {
        let first = place(&scratch, &format!("first-{mounted}"), mounted);
        let second = Place::new(scratch.path().join(format!("second-{mounted}")));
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
        assert!(!records(place.at()).exists());
        assert!(!place.at().join(".replaced").exists());
    }
}

/// Cut off before its record stood, a switch has moved nothing and left an empty directory.
#[test]
fn a_switch_cut_off_before_its_record_stood_moved_nothing() {
    let scratch = Scratch::named("before-a-record");
    let place = place(&scratch, "one", true);
    assert!(std::fs::create_dir(place.replaced()).is_ok());

    assert!(Place::found(std::slice::from_ref(&place), TIME).is_ok());

    assert_eq!(held(&place), old());
    assert!(!place.replaced().exists());
}

#[test]
fn a_record_that_cannot_be_read_moves_nothing_and_stays() {
    let scratch = Scratch::named("half-a-record");
    let place = place(&scratch, "one", true);
    write(&records(place.at()), "[{");

    assert!(Place::found(std::slice::from_ref(&place), TIME).is_err());

    assert_eq!(held(&place), old());
    assert_eq!(holds(&place.staged()), new());
    assert!(records(place.at()).exists());
}

/// The old files lie on a disk that is not mounted now: the record that says where they go
/// waits for it.
#[test]
fn a_record_waits_for_what_it_moved() {
    let scratch = Scratch::named("record-waits");
    let place = place(&scratch, "one", true);
    let Ok(cut_off) = switch(vec![place.clone()]) else {
        unreachable!("nothing stands in its way")
    };
    drop(cut_off);
    let away = scratch.path().join("away");
    assert!(std::fs::rename(place.at(), &away).is_ok());

    let refused = Place::found(std::slice::from_ref(&place), TIME).err();

    assert!(refused.is_some_and(|why| why.kind() == std::io::ErrorKind::NotFound));
    assert!(std::fs::rename(&away, place.at()).is_ok());
    assert!(Place::found(std::slice::from_ref(&place), TIME).is_ok());
    assert_eq!(held(&place), old());
}

/// Two switches under way at once are recorded in one file, and one ends without the other.
#[test]
fn two_mount_points_share_one_record_file() {
    let scratch = Scratch::named("one-record-file");
    let places = [place(&scratch, "one", true), place(&scratch, "two", true)];
    let Ok(cut_off) = switch(places.to_vec()) else {
        unreachable!("nothing stands in its way")
    };
    drop(cut_off);

    for place in &places {
        assert!(records(place.at()).exists());
        assert!(Place::found(std::slice::from_ref(place), TIME).is_ok());
        assert_eq!(held(place), old());
    }
    assert!(!records(places[0].at()).exists());
}

#[test]
fn a_mount_point_with_nowhere_to_record_is_not_switched() {
    let scratch = Scratch::named("nowhere-to-record");
    let recorded = place(&scratch, "one", true);
    let place = Place::mounted(recorded.at().to_path_buf(), None);

    let refused = switch(vec![place.clone()]).err();

    assert!(refused.is_some_and(|refused| refused.astray.is_empty()));
    assert_eq!(held(&place), old());
    assert!(!place.replaced().exists());
}

/// A service writes its own directory, and what it writes there as a record is none.
#[test]
fn a_record_a_service_planted_in_its_directory_moves_nothing() {
    let scratch = Scratch::named("planted-record");
    let place = place(&scratch, "one", true);
    let victim = scratch.path().join("victim");
    write(&victim, "ours");
    assert!(std::fs::create_dir(place.replaced()).is_ok());
    let planted = planted(place.at(), "../../victim");
    write(&place.at().join(RECORD), &planted);

    assert!(Place::found(std::slice::from_ref(&place), TIME).is_ok());

    assert_eq!(
        std::fs::read_to_string(&victim).ok().as_deref(),
        Some("ours")
    );
    assert_eq!(held(&place), old());
}

/// The record of a switch at `at` that takes `name` out and puts it in.
fn planted(at: &Path, name: &str) -> String {
    let names = super::Record {
        before: vec![name.into()],
        after: vec![name.into()],
    };
    serde_json::json!([{ "at": at, "moves": names }]).to_string()
}

/// Whatever file a record is read from, a name in it is one plain entry of the directory and
/// none of the switch's own.
#[test]
fn a_record_that_names_anything_but_a_plain_entry_moves_nothing() {
    let scratch = Scratch::named("record-climbs");
    let merged = merging(&scratch);
    let mounted = place(&scratch, "one", true);
    let victim = scratch.path().join("victim");
    write(&victim, "ours");
    for (place, file) in [
        (&merged, merged.at().join(RECORD)),
        (&mounted, records(mounted.at())),
    ] {
        let before = held(place);
        assert!(std::fs::create_dir(place.replaced()).is_ok());
        let absolute = victim.display().to_string();
        for name in [
            "../../victim",
            "..",
            ".",
            "",
            "a/b",
            "both/",
            ".kept-7",
            ".Kept-7",
            RECORD,
            &absolute,
        ] {
            write(&file, &planted(place.at(), name));

            let refused = Place::found(std::slice::from_ref(place), TIME).err();

            assert!(
                refused.is_some_and(|why| why.kind() == std::io::ErrorKind::InvalidData),
                "{name}"
            );
            assert_eq!(held(place), before, "{name}");
        }
    }
    assert_eq!(
        std::fs::read_to_string(&victim).ok().as_deref(),
        Some("ours")
    );
}

#[test]
fn a_staged_copy_with_a_reserved_name_is_not_switched() {
    let scratch = Scratch::named("staged-reserved");
    for name in [RECORD, ".switching.writing", ".replaced", ".kept-7"] {
        let place = place(&scratch, name.trim_start_matches('.'), true);
        write(&place.staged().join(name), "planted");

        let refused = switch(vec![place.clone()]).err();

        assert!(
            refused.is_some_and(|refused| refused.why.kind() == std::io::ErrorKind::InvalidData),
            "{name}"
        );
        assert_eq!(held(&place), old(), "{name}");
    }
}

/// A link where a switch keeps a directory of its own is followed by nothing.
#[cfg(unix)]
#[test]
fn a_link_where_a_switch_keeps_a_directory_moves_nothing() {
    let refused = |done: std::io::Result<()>| {
        done.is_err_and(|why| why.kind() == std::io::ErrorKind::InvalidData)
    };
    for (which, name) in [("staged", ".restoring"), ("replaced", ".replaced")] {
        let scratch = Scratch::named(&format!("planted-link-{which}"));
        let elsewhere = scratch.path().join("elsewhere");
        write(&elsewhere.join("both"), "theirs");
        let place = place(&scratch, "one", true);
        let Ok(cut_off) = switch(vec![place.clone()]) else {
            unreachable!("nothing stands in its way")
        };
        drop(cut_off);
        let theirs = place.at().join(name);
        assert!(std::fs::rename(&theirs, scratch.path().join("moved")).is_ok());
        assert!(std::os::unix::fs::symlink(&elsewhere, &theirs).is_ok());
        let one = std::slice::from_ref(&place);

        assert!(refused(Place::found(one, TIME).map(drop)), "{which}");
        assert!(std::fs::remove_file(records(place.at())).is_ok());
        assert!(refused(Place::found(one, TIME).map(drop)), "{which}");
        if which == "replaced" {
            assert!(refused(super::settled(one, TIME).map(drop)));
        } else {
            let unswitched = switch(vec![place.clone()]).err();
            assert!(unswitched.is_some_and(|why| refused(Err(why.why))));
        }

        let theirs = [("both".to_owned(), "theirs".to_owned())];
        assert_eq!(holds(&elsewhere), theirs, "{which}");
        assert_eq!(held(&place), new(), "{which}");
    }
}

/// A record that is a link names nothing, wherever the link leads, and is not written through.
#[cfg(unix)]
#[test]
fn a_record_that_is_a_link_is_neither_read_nor_written() {
    let scratch = Scratch::named("linked-record");
    let place = merging(&scratch);
    assert!(std::fs::create_dir(place.replaced()).is_ok());
    let theirs = scratch.path().join("theirs");
    let text = planted(place.at(), "both");
    write(&theirs, &text);
    assert!(std::os::unix::fs::symlink(&theirs, place.at().join(RECORD)).is_ok());

    let found = Place::found(std::slice::from_ref(&place), TIME);
    assert!(std::fs::remove_dir(place.replaced()).is_ok());
    let refused = switch(vec![place.clone()]);

    assert!(found.is_err() && refused.is_err());
    assert_eq!(std::fs::read_to_string(&theirs).ok(), Some(text));
    assert!(place.at().join("both").exists());
}

/// What nothing needs any more is answered for deletion: a directory of a switch's, no link a
/// service put at such a name and no name that only begins like one.
#[cfg(unix)]
#[test]
fn a_planted_link_is_not_answered_as_something_to_delete() {
    let scratch = Scratch::named("planted-discarded");
    let place = Place::mounted(scratch.path().join("one"), None);
    let elsewhere = scratch.path().join("elsewhere");
    write(&elsewhere.join("file"), "theirs");
    write(&place.at().join(".discarded-7/file"), "gone");
    write(&place.at().join(".discarded-later/file"), "theirs");
    for name in [".discarded-8", ".kept-8"] {
        assert!(std::os::unix::fs::symlink(&elsewhere, place.at().join(name)).is_ok());
    }

    let found = Place::found(std::slice::from_ref(&place), TIME).unwrap_or_default();

    assert_eq!(found.discarded, [place.at().join(".discarded-7")]);
    assert_eq!(place.kept().ok(), Some(Vec::new()));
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
    let place = Place::new(scratch.path().join("one"));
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
    let inside = standing(scratch.path().join("one"), true);
    assert!(std::fs::create_dir_all(records(inside.at())).is_ok());

    assert!(inside.recorded().is_err());
    assert!(Place::found(&[inside], TIME).is_err());
    let missing = Place::new(scratch.path().join("nowhere/one"));
    assert!(missing.kept().is_ok_and(|kept| kept.is_empty()));
    let file = scratch.path().join("a-file");
    assert!(std::fs::write(&file, "in the way").is_ok());
    assert!(Place::new(file.join("one")).kept().is_err());
    let nameless = Place::new(PathBuf::from("/"));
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
        ".switching.writing",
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

    let led = Place::of(&link, None);

    assert_eq!(Some(led.at().to_path_buf()), elsewhere.canonicalize().ok());
    assert!(!led.is_within());
    assert_eq!(Place::of(&elsewhere, None).at(), elsewhere);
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
    assert!(switched.settle(TIME).is_ok_and(|let_go| {
        let_go
            .iter()
            .all(|gone| std::fs::remove_dir_all(gone).is_ok())
    }));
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
        Place::new(at.clone()),
        Place::mounted(at.clone(), Some(records(&scratch.path().join("above")))),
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
    assert_eq!(Place::of(Path::new(""), None).at(), Path::new(""));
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

/// Where a file system takes several spellings for one name, any of them would lie where the
/// switch keeps its own.
#[test]
fn a_reserved_name_is_one_in_every_spelling_a_file_system_may_take_for_it() {
    for spelt in [
        ".Replaced",
        ".RESTORING",
        ".Switching",
        ".\u{17f}witching",
        ".\u{212a}ept-7",
        ".DISCARDED-7-2",
        ".re\u{200c}placed",
        ".replaced.",
        ".replaced ",
        ".replaced::$DATA",
    ] {
        assert!(Place::is_reserved(spelt.as_ref()), "{spelt:?}");
        assert!(Place::is_ours(&format!("sonarr{spelt}")) || spelt.contains("witching"));
    }
    for other in [".replaced2", ".kept", ".Kept-safe", "Replaced", ".switch"] {
        assert!(!Place::is_reserved(other.as_ref()), "{other:?}");
    }
}

#[test]
fn a_rename_takes_the_place_of_nothing() {
    let scratch = Scratch::named("in-the-way");
    let place = place(&scratch, "one", false);
    write(&place.replaced(), "somebody's own");

    let refused = switch(vec![place.clone()]).err();

    assert!(refused.is_some_and(|refused| {
        refused.why.kind() == std::io::ErrorKind::AlreadyExists && refused.astray.is_empty()
    }));
    assert_eq!(held(&place), old());
    let theirs = std::fs::read_to_string(place.replaced());
    assert_eq!(theirs.ok().as_deref(), Some("somebody's own"));
}
