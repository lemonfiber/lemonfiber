use std::path::Path;

use super::super::carrying_out;
use super::{Reach, Staying, A_ROOT, NEEDED, NOT_ITS_OWN};
use crate::config::paths::Paths;
use crate::config::store;
use crate::error::codes::setup::{NOT_MOVED_BACK, NOT_REMOVED, NOT_REWOUND, NOT_WITHDRAWN};
use crate::journal::{Action, Undo};
use lemonfiber_fixtures::scratch::Scratch;

/// The undo that is `action`.
fn undoing(action: Action) -> Undo {
    Undo {
        target: "journal".to_owned(),
        action,
    }
}

/// `at` as the journal spells it.
fn said(at: &Path) -> String {
    at.display().to_string()
}

/// A journal is the operator's to write, so a file, a directory or a region it names outside
/// lemonfiber's own directories is refused with what stands there untouched, stepping back up
/// out of one of them included; one that is not there is nothing to reverse.
#[test]
fn a_path_the_journal_names_outside_lemonfibers_directories_is_left_alone() {
    let dir = Scratch::unmade("outside");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let reach = Reach::of(&paths);
    assert!(std::fs::create_dir_all(dir.join("etc/empty")).is_ok());
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    let theirs = dir.join("etc/passwd");
    let held = crate::region::put("root\n", "plugin komga", "ours\n");
    assert!(std::fs::write(&theirs, &held).is_ok());
    let written = crate::materialised::checksum(held.as_bytes());
    let rewind = |at: &Path| Action::Rewind {
        path: said(at),
        previous: "operator\n".to_owned(),
        written,
    };
    let delete = |at: &Path| Action::Delete { path: said(at) };
    let withdraw = Action::Withdraw {
        path: said(&theirs),
        key: "config/caddy/Caddyfile".to_owned(),
        owner: "plugin komga".to_owned(),
        written: crate::materialised::checksum(b"ours\n"),
    };
    let moved = Action::MoveBack {
        from: said(&dir.join("etc/config/komga/state")),
        to: said(&dir.join("etc/mounts/komga/state")),
    };

    for (action, code) in [
        (rewind(&theirs), NOT_REWOUND),
        (
            rewind(&paths.config_dir().join("../../etc/passwd")),
            NOT_REWOUND,
        ),
        (delete(&theirs), NOT_REMOVED),
        (delete(&dir.join("etc/empty")), NOT_REMOVED),
        (withdraw, NOT_WITHDRAWN),
        (moved, NOT_MOVED_BACK),
    ] {
        let named = format!("{action:?}");
        let carried = carrying_out(
            &lemonfiber_adapters::Disk,
            &[undoing(action)],
            &reach,
            Vec::new(),
        );
        let Err(refused) = carried else {
            unreachable!("{named} was carried out")
        };
        assert_eq!(refused.code, code, "{named}");
        let detail = format!("{refused:?}");
        assert!(
            detail.contains("lies outside lemonfiber's own"),
            "{named}: {detail}"
        );
    }
    assert_eq!(std::fs::read_to_string(&theirs).ok(), Some(held));
    assert!(dir.join("etc/empty").is_dir());

    for gone in [rewind(&dir.join("etc/gone")), delete(&dir.join("etc/gone"))] {
        let carried = carrying_out(
            &lemonfiber_adapters::Disk,
            &[undoing(gone)],
            &reach,
            Vec::new(),
        );
        assert_eq!(carried.ok().map(|carried| carried.done.len()), Some(1));
    }
}

/// An empty directory of the data location, or on the way to it, is taken away again, whether
/// setup, the environment file or the journal's own record of the setting says where it is; a
/// file there is the household's.
#[test]
fn a_directory_of_the_data_location_is_taken_away_and_a_file_of_it_never() {
    for told in ["setup", "settings", "journal"] {
        let dir = Scratch::unmade(told);
        let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
        let (above, media) = (dir.join("srv"), dir.join("srv/media"));
        let film = media.join("film.mkv");
        assert!(std::fs::create_dir_all(&media).is_ok());
        assert!(std::fs::write(&film, "film").is_ok());
        let mut undos = Vec::new();
        let mut reach = Reach::of(&paths);
        match told {
            "setup" => reach = reach.with_data(Some(media.clone())),
            "settings" => {
                let named = store::set(&paths.env_file(), "DATA_ROOT", &said(&media));
                assert!(named.is_ok(), "{named:?}");
            }
            _ => undos.push(undoing(Action::Restore {
                key: "DATA_ROOT".to_owned(),
                value: None,
                wrote: said(&media),
            })),
        }
        let carried =
            |undos: &[Undo]| carrying_out(&lemonfiber_adapters::Disk, undos, &reach, Vec::new());

        let filed = carried(
            &[
                undos.clone(),
                vec![undoing(Action::Delete { path: said(&film) })],
            ]
            .concat(),
        );
        assert!(
            matches!(filed, Err(problem) if problem.code == NOT_REMOVED),
            "{told}"
        );
        assert!(film.is_file(), "{told}");

        assert!(std::fs::remove_file(&film).is_ok());
        undos.extend([&media, &above].map(|at| undoing(Action::Delete { path: said(at) })));
        let taken = carried(&undos);
        assert!(taken.is_ok(), "{told}: {taken:?}");
        assert!(!above.exists(), "{told}");
    }
}

/// The directory the project is kept in is one of lemonfiber's own wherever the operator put it.
#[test]
fn a_file_of_the_operators_own_stack_directory_is_written_back() {
    let dir = Scratch::unmade("own-stack");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let stack = dir.join("elsewhere");
    let file = stack.join("compose.yml");
    assert!(std::fs::create_dir_all(&stack).is_ok());
    assert!(std::fs::write(&file, "after\n").is_ok());
    let reach = Reach::of(&paths).with_project(Some(stack.clone()));
    let rewind = undoing(Action::Rewind {
        path: said(&file),
        previous: "before\n".to_owned(),
        written: crate::materialised::checksum(b"after\n"),
    });

    let carried = carrying_out(&lemonfiber_adapters::Disk, &[rewind], &reach, Vec::new());

    assert_eq!(carried.ok().map(|carried| carried.done.len()), Some(1));
    let held = std::fs::read_to_string(&file);
    assert_eq!(held.ok().as_deref(), Some("before\n"));
    assert!(!reach.holds(&stack));
}

/// A region in a file of lemonfiber's own that a link stands in place of is not taken out, and
/// what the link leads to is left as it is.
#[cfg(unix)]
#[test]
fn a_region_behind_a_link_is_not_taken_out() {
    let dir = Scratch::unmade("linked-region");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    let theirs = dir.join("theirs");
    let held = crate::region::put("root\n", "plugin komga", "ours\n");
    assert!(std::fs::write(&theirs, &held).is_ok());
    let link = paths.config_dir().join("Caddyfile");
    assert!(std::os::unix::fs::symlink(&theirs, &link).is_ok());
    let withdraw = undoing(Action::Withdraw {
        path: said(&link),
        key: "config/caddy/Caddyfile".to_owned(),
        owner: "plugin komga".to_owned(),
        written: crate::materialised::checksum(b"ours\n"),
    });

    let carried = carrying_out(
        &lemonfiber_adapters::Disk,
        &[withdraw],
        &Reach::of(&paths),
        Vec::new(),
    );

    assert_eq!(carried.err().map(|why| why.code), Some(NOT_WITHDRAWN));
    assert_eq!(std::fs::read_to_string(&theirs).ok(), Some(held));
}

/// On the word of a journal somebody else can write, root takes away an empty directory of
/// lemonfiber's own that nothing else needs, and no other: each one it leaves is told with why,
/// and what stands after it is put back all the same.
#[test]
fn root_takes_away_no_directory_but_an_empty_one_of_lemonfibers_own() {
    let dir = Scratch::unmade("root-staying");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let own = |name: &str| paths.data_dir().join(name);
    let run = dir.join("run/sshd");
    for made in [&run, &own("kept/deeper"), &own("going"), &paths.stack()] {
        assert!(std::fs::create_dir_all(made).is_ok());
    }
    assert!(std::fs::write(own("kept/deeper/file"), "kept").is_ok());
    let delete = |at: &Path| undoing(Action::Delete { path: said(at) });
    let told = undoing(Action::Restore {
        key: "DATA_ROOT".to_owned(),
        value: None,
        wrote: "/".to_owned(),
    });
    let needed = delete(&own("kept/deeper/file"));
    let undos = [
        told,
        delete(&run),
        delete(&own("kept/deeper")),
        delete(&paths.stack()),
        delete(paths.data_dir()),
        delete(&own("going")),
    ];
    let reach = Reach::of(&paths).beside_what(&[needed]).with_root();

    let carried = carrying_out(&lemonfiber_adapters::Disk, &undos, &reach, Vec::new());

    let staying = |at: &Path, because| Staying {
        at: said(at),
        because,
    };
    assert_eq!(
        carried.map(|carried| carried.staying).ok(),
        Some(vec![
            staying(&run, NOT_ITS_OWN),
            staying(&own("kept/deeper"), NEEDED),
            staying(&paths.stack(), A_ROOT),
            staying(paths.data_dir(), A_ROOT),
        ])
    );
    assert!(run.is_dir() && own("kept/deeper").is_dir() && paths.stack().is_dir());
    assert!(!own("going").exists());
}

/// A directory stays where any change that is not reversed is about a file in it that is still
/// there, and one no such change is about, or only one whose file has gone, goes.
#[test]
fn root_leaves_a_directory_any_standing_change_is_about() {
    let dir = Scratch::unmade("root-needed");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let own = |name: &str| paths.data_dir().join(name);
    let within = |name: &str| said(&own(name).join("file"));
    let standing = [
        Action::Rewind {
            path: within("rewound"),
            previous: String::new(),
            written: 0,
        },
        Action::Withdraw {
            path: within("withdrawn"),
            key: "file".to_owned(),
            owner: "plugin komga".to_owned(),
            written: 0,
        },
        Action::Reseed {
            path: within("reseeded"),
            plugin: "komga".to_owned(),
            secret: "one".to_owned(),
            written: 0,
        },
        Action::MoveBack {
            from: within("from"),
            to: within("to"),
        },
        Action::Restore {
            key: "PORT".to_owned(),
            value: None,
            wrote: within("set"),
        },
    ]
    .map(undoing);
    let reach = Reach::of(&paths).beside_what(&standing).with_root();

    for (name, stays) in [
        ("rewound", true),
        ("withdrawn", true),
        ("reseeded", true),
        ("from", true),
        ("to", true),
        ("set", false),
    ] {
        assert!(std::fs::create_dir_all(own(name)).is_ok());
        assert!(std::fs::write(own(name).join("file"), "kept").is_ok());
        let undo = undoing(Action::Delete {
            path: said(&own(name)),
        });
        let carried = || {
            let undos = std::slice::from_ref(&undo);
            carrying_out(&lemonfiber_adapters::Disk, undos, &reach, Vec::new())
        };
        let told = carried().map(|carried| !carried.staying.is_empty()).ok();
        assert_eq!(told, Some(stays), "{name}");
        assert!(std::fs::remove_file(own(name).join("file")).is_ok());
        assert!(carried().is_ok_and(|carried| carried.staying.is_empty()));
        assert!(!own(name).exists(), "{name}");
    }
}

/// A file of lemonfiber's own that is gone has nothing to be written back to.
#[test]
fn a_file_of_lemonfibers_own_that_is_gone_is_not_brought_back() {
    let dir = Scratch::unmade("own-gone");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let gone = paths.config_dir().join("gone");
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    let rewind = undoing(Action::Rewind {
        path: said(&gone),
        previous: "before".to_owned(),
        written: 0,
    });

    let carried = carrying_out(
        &lemonfiber_adapters::Disk,
        &[rewind],
        &Reach::of(&paths),
        Vec::new(),
    );

    assert!(carried.is_ok());
    assert!(!gone.exists());
}

/// What stands where a file of lemonfiber's own was and is no file is not written over, and the
/// refusal names it.
#[test]
fn what_is_no_file_among_lemonfibers_own_is_not_written_back() {
    let dir = Scratch::unmade("own-no-file");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let at = paths.config_dir().join("a-directory");
    assert!(std::fs::create_dir_all(&at).is_ok());
    let rewind = undoing(Action::Rewind {
        path: said(&at),
        previous: "before".to_owned(),
        written: 0,
    });

    let carried = carrying_out(
        &lemonfiber_adapters::Disk,
        &[rewind],
        &Reach::of(&paths),
        Vec::new(),
    );

    assert_eq!(carried.err().map(|problem| problem.code), Some(NOT_REWOUND));
    assert!(at.is_dir());
}

/// A file the journal names outside lemonfiber's own directories is not opened to be told from
/// what a reversal would write.
#[cfg(unix)]
#[test]
fn a_file_outside_lemonfibers_directories_is_refused_before_it_is_read() {
    let dir = Scratch::unmade("unread");
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let pipe = dir.join("pipe");
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    assert!(std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .is_ok_and(|ended| ended.success()));
    let rewind = undoing(Action::Rewind {
        path: said(&pipe),
        previous: "before".to_owned(),
        written: 0,
    });

    let carried = carrying_out(
        &lemonfiber_adapters::Disk,
        &[rewind],
        &Reach::of(&paths),
        Vec::new(),
    );

    let detail = format!("{:?}", carried.err());
    assert!(detail.contains("lies outside lemonfiber's own"), "{detail}");
}
