use std::path::{Path, PathBuf};

use lemonfiber_adapters::Disk;
use lemonfiber_fixtures::scratch::Scratch;

use super::Aside;
use crate::within::stands;

const HELD: [(&str, &str); 2] = [("settings.json", "theirs"), ("db/kept", "theirs")];

fn written(at: &Path, text: &str) {
    let made = at.parent().map(std::fs::create_dir_all);
    assert!(made.is_some_and(|made| made.is_ok()));
    assert!(std::fs::write(at, text).is_ok());
}

/// The directory of a service of the stack `scratch` that holds [`HELD`].
fn holding(scratch: &Scratch) -> Aside {
    let aside = Aside::of(scratch, "requests");
    for (path, text) in HELD {
        written(&aside.at.join(path), text);
    }
    aside
}

fn read(at: &Path) -> Vec<Option<String>> {
    HELD.iter()
        .map(|(path, _)| std::fs::read_to_string(at.join(path)).ok())
        .collect()
}

/// Whether the directory holds [`HELD`] again and nothing is left beside it.
fn whole(aside: &Aside) -> bool {
    let beside: [&PathBuf; 3] = [&aside.whole, &aside.part, &aside.done];
    read(&aside.at)
        .iter()
        .all(|held| held.as_deref() == Some("theirs"))
        && !beside.into_iter().any(|at| stands(at))
}

#[test]
fn what_is_taken_leaves_the_directory_itself_and_comes_back_whole() {
    let scratch = Scratch::new("aside-taken");
    let aside = holding(&scratch);

    assert!(aside.taken(&Disk).is_ok());

    assert!(aside.holds() && aside.at.is_dir());
    assert_eq!(read(&aside.at), [None, None]);
    written(&aside.at.join("settings.json"), "new");
    written(&aside.at.join("db/new"), "new");

    assert!(aside.put_back().is_ok() && aside.settled().is_ok());

    assert!(whole(&aside) && !stands(&aside.at.join("db/new")));
}

/// Wherever putting back was cut off, what was held then is what is there at the end, whether
/// it is put back again or taken once more.
#[test]
fn putting_back_that_was_cut_off_loses_nothing() {
    type Cut = fn(&Aside);
    let cuts: [(&str, Cut); 3] = [
        ("cleared", |aside| {
            assert!(crate::within::cleared(&aside.at).is_ok());
            assert!(std::fs::rename(&aside.whole, &aside.part).is_ok());
        }),
        ("copying", |aside| {
            assert!(std::fs::rename(&aside.whole, &aside.part).is_ok());
            written(&aside.at.join("db/kept"), "the");
        }),
        ("sweeping", |aside| {
            assert!(crate::within::brought_back(&aside.whole, &aside.at).is_ok());
            assert!(std::fs::rename(&aside.whole, &aside.done).is_ok());
            assert!(std::fs::remove_dir_all(aside.done.join("db")).is_ok());
        }),
    ];
    for (name, cut) in cuts {
        for again in [false, true] {
            let scratch = Scratch::new(&format!("aside-{name}-{again}"));
            let aside = holding(&scratch);
            assert!(aside.taken(&Disk).is_ok());
            cut(&aside);
            if again {
                assert!(aside.taken(&Disk).is_ok(), "{name}");
                assert_eq!(read(&aside.at), [None, None], "{name}");
            }

            assert!(aside.put_back().is_ok(), "{name}");
            assert!(aside.settled().is_ok(), "{name}");
            assert!(aside.forgotten(), "{name}");

            assert!(whole(&aside), "{name}, taken again: {again}");
        }
    }
}

#[test]
fn a_directory_that_is_a_link_is_not_emptied() {
    let scratch = Scratch::new("aside-linked");
    let aside = Aside::of(&scratch, "requests");
    let theirs = scratch.join("elsewhere");
    for (path, text) in HELD {
        written(&theirs.join(path), text);
    }
    let above = aside.at.parent().map(std::fs::create_dir_all);
    assert!(above.is_some_and(|made| made.is_ok()));
    if lemonfiber_platform::fs::link_directory(&theirs, &aside.at).is_err() {
        return;
    }

    assert!(aside.taken(&Disk).is_err());

    assert!(!aside.holds());
    assert!(read(&theirs).iter().all(Option::is_some));
}
