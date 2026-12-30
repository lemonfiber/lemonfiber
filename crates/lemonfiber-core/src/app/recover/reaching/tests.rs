use std::path::Path;

use super::super::carrying_out;
use super::Reach;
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
