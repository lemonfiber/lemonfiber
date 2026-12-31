use std::cell::Cell;
use std::ffi::OsStr;
use std::io::Read as _;
use std::os::unix::fs::{lchown, symlink, MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use rustix::fs::{openat, Mode};

use super::super::begun::{beside, sole, Names, Unopened};
use super::{names, reading, Source, OPENING};
use crate::beneath::{Kind, Taken};
use crate::scratch::Scratch;

/// The user and group the stack belongs to.
const OPERATOR: (u32, u32) = (1000, 1001);

/// A new directory with every link on the way to it resolved.
fn scratch(name: &str) -> (Scratch, PathBuf) {
    let dir = Scratch::new(name);
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    (dir, real)
}

/// `at` itself given to the operator where root runs this, and whether root does.
fn given(at: &Path) -> bool {
    let as_root = std::fs::symlink_metadata(at).is_ok_and(|found| found.uid() == 0);
    if as_root {
        assert!(lchown(at, Some(OPERATOR.0), Some(OPERATOR.1)).is_ok());
    }
    as_root
}

/// What the file `at` holds, as it is read.
fn held(at: &Path) -> Option<String> {
    let mut held = String::new();
    reading(at).ok()?.read_to_string(&mut held).ok()?;
    Some(held)
}

/// Run by root in a directory of the operator's, nothing is read through a link of theirs, on
/// the way or at the name.
#[test]
fn root_reads_nothing_through_a_link_of_the_operators() {
    let (_dir, real) = scratch("root-reads-link");
    let at = |name: &str| real.join(name);
    for name in ["home", "outside"] {
        assert!(std::fs::create_dir(at(name)).is_ok());
    }
    assert!(std::fs::write(at("outside/secret"), "roots").is_ok());
    assert!(symlink(at("outside"), at("home/way")).is_ok());
    assert!(symlink(at("outside/secret"), at("home/last")).is_ok());
    let as_root = given(&at("home"));
    for name in ["home/way", "home/last"] {
        given(&at(name));
    }

    for name in ["home/way/secret", "home/last"] {
        let got = held(&at(name));
        assert_eq!(got.is_some(), !as_root, "{name}: {got:?}");
    }
    assert_eq!(names(&at("home/way")).is_ok(), !as_root);
}

/// Run by root in a directory of the operator's, a second name of a file that is not theirs is
/// not read, and a file of their own is, whatever names it has.
#[test]
fn root_reads_no_second_name_the_operator_gave_a_file_of_roots() {
    let (_dir, real) = scratch("root-reads-name");
    let at = |name: &str| real.join(name);
    assert!(std::fs::create_dir(at("home")).is_ok());
    assert!(std::fs::write(at("secret"), "roots").is_ok());
    assert!(std::fs::write(at("home/own"), "own").is_ok());
    assert!(std::fs::hard_link(at("home/own"), at("home/again")).is_ok());
    assert!(std::fs::hard_link(at("secret"), at("home/second")).is_ok());
    let as_root = given(&at("home"));
    given(&at("home/own"));

    assert_eq!(held(&at("home/second")).is_some(), !as_root);
    for name in ["home/own", "home/again"] {
        assert_eq!(held(&at(name)).as_deref(), Some("own"), "{name}");
    }
}

/// Run by root in a directory of the operator's, a file of root's is not read by its path,
/// whatever became of its other names, unless this run made it; in a service's directory it is
/// taken with the rest while it has one name, and told as root's.
#[test]
fn root_reads_no_file_of_roots_in_the_operators_directory_that_it_did_not_make() {
    let (_dir, real) = scratch("root-reads-left");
    let at = |name: &str| real.join(name);
    assert!(std::fs::create_dir(at("home")).is_ok());
    assert!(std::fs::write(at("secret"), "roots").is_ok());
    assert!(std::fs::hard_link(at("secret"), at("home/left")).is_ok());
    assert!(std::fs::remove_file(at("secret")).is_ok());
    assert!(crate::fs::write_shared(&at("home/ours"), b"ours").is_ok());
    let as_root = given(&at("home"));

    let refused = reading(&at("home/left")).err().map(|why| why.to_string());
    assert_eq!(refused.is_some(), as_root);
    assert!(refused.is_none_or(|why| why.contains("this run did not make it")));
    assert_eq!(held(&at("home/ours")).as_deref(), Some("ours"));
    let beneath = |name: &str| super::super::bytes(&at(name), &real, 64);
    assert_eq!(beneath("home/left").is_err(), as_root);
    assert_eq!(beneath("home/ours"), Ok(Some(b"ours".to_vec())));
    let Ok(Source::Directory(tree)) = Source::at(&at("home")) else {
        unreachable!("the directory was just made");
    };
    let left = OsStr::new("left");
    assert_eq!(tree.file(left).is_err(), as_root);
    assert_eq!(Source::at(&at("home/left")).is_err(), as_root);
    let taken = || match tree.taken(left) {
        Ok(Taken::File { roots, .. }) => Some(roots),
        _ => None,
    };
    assert_eq!(taken(), Some(as_root));
    assert!(std::fs::hard_link(at("home/left"), at("other")).is_ok());
    assert_eq!(taken(), (!as_root).then_some(false));
}

/// Run by root, a second name in a directory of root's that anybody may put one in is refused,
/// and one in a directory only root can is read.
#[test]
fn root_reads_no_second_name_anybody_could_have_given() {
    let (_dir, real) = scratch("root-reads-open");
    assert!(std::fs::write(real.join("secret"), "roots").is_ok());
    let as_root = std::fs::metadata(&real).is_ok_and(|found| found.uid() == 0);
    for (name, mode) in [("open", 0o777), ("sticky", 0o1777), ("closed", 0o755)] {
        let shared = real.join(name);
        assert!(std::fs::create_dir(&shared).is_ok());
        let permissions = std::fs::Permissions::from_mode(mode);
        assert!(std::fs::set_permissions(&shared, permissions).is_ok());
        let second = shared.join("second");
        assert!(std::fs::hard_link(real.join("secret"), &second).is_ok());

        let got = held(&second).is_some();
        assert_eq!(got, !as_root || name == "closed", "{name}");
    }
}

/// A name taken away once the file is open says nothing of the file having been the only one: it
/// is looked for again at its name, a file put in its place is the one opened, and one replaced
/// each time is given up on.
#[test]
fn a_name_taken_away_once_it_is_open_is_never_taken_for_the_only_one() {
    let (_dir, real) = scratch("raced");
    let (at, outside) = (real.join("name"), real.join("outside"));
    assert!(std::fs::write(&outside, "roots").is_ok());
    let (here, name) =
        beside(&at).unwrap_or_else(|why| unreachable!("the directory was just made: {why}"));
    let open = || openat(&here, name, OPENING, Mode::empty());
    let replaced = |by: &str| {
        let next = real.join("next");
        std::fs::write(&next, by).and_then(|()| std::fs::rename(&next, &at))
    };

    assert!(std::fs::hard_link(&outside, &at).is_ok());
    let gone = sole((&here, name), Names::Written, &|| {
        let file = open();
        let _ = std::fs::remove_file(&at);
        file
    });
    assert!(gone.is_err(), "{gone:?}");

    assert!(std::fs::write(&at, "first").is_ok());
    let first = Cell::new(true);
    let found = sole((&here, name), Names::Written, &|| {
        let file = open();
        if first.take() {
            assert!(replaced("second").is_ok());
        }
        file
    });
    let mut got = String::new();
    if let Ok(Ok(file)) = found {
        let _ = std::fs::File::from(file).read_to_string(&mut got);
    }
    assert_eq!(got, "second");

    let never = sole((&here, name), Names::Read, &|| {
        let file = open();
        assert!(replaced("again").is_ok());
        file
    });
    assert!(matches!(never, Ok(Err(Unopened::Led))), "{never:?}");
    assert!(sole((&here, OsStr::new("name")), Names::Any, &open).is_ok_and(|one| one.is_ok()));
}

/// Whether `at` is there to be copied, and as a directory.
fn source(at: &Path) -> Option<bool> {
    Source::at(at)
        .ok()
        .map(|source| matches!(source, Source::Directory(_)))
}

/// Run by root, a link of the operator's is followed to what is theirs, a directory or a file,
/// and to nothing else; run by anybody else, wherever it leads.
#[test]
fn root_copies_through_a_link_only_what_is_its_owners() {
    let (_dir, real) = scratch("source-led");
    let at = |name: &str| real.join(name);
    for name in ["home", "home/moved", "outside"] {
        assert!(std::fs::create_dir(at(name)).is_ok());
    }
    assert!(std::fs::write(at("home/moved/file"), "own").is_ok());
    assert!(std::fs::write(at("outside/secret"), "roots").is_ok());
    for (to, name) in [
        ("home/moved", "own"),
        ("home/moved/file", "own-file"),
        ("outside", "roots"),
        ("outside/secret", "roots-file"),
        ("home/moved/later", "nowhere"),
    ] {
        assert!(symlink(at(to), at("home").join(name)).is_ok());
    }
    assert!(std::fs::hard_link(at("outside/secret"), at("home/second")).is_ok());
    let as_root = given(&at("home"));
    for name in [
        "moved",
        "moved/file",
        "own",
        "own-file",
        "roots",
        "roots-file",
    ] {
        given(&at("home").join(name));
    }

    assert_eq!(source(&at("home/moved")), Some(true));
    assert_eq!(source(&at("home/own")), Some(true));
    assert_eq!(source(&at("home/own-file")), Some(false));
    assert_eq!(source(&at("home/moved/file/deeper")), None);
    assert_eq!(source(&at("home/nowhere")), None);
    assert_eq!(source(&at("home/absent/deeper")), None);
    assert_eq!(source(Path::new("/dev/null")), Some(false));
    for (name, directory) in [("roots", true), ("roots-file", false), ("second", false)] {
        let led = source(&at("home").join(name));
        assert_eq!(led, (!as_root).then_some(directory), "{name}");
    }
}

/// A tree says what each entry is and opens it through its own handle: what is put at a name
/// after it was looked at, or at the tree's own, is never gone into.
#[test]
fn a_tree_being_copied_is_gone_through_by_its_handles() {
    let (_dir, real) = scratch("tree");
    let at = |name: &str| real.join(name);
    for name in ["tree", "tree/deep", "outside"] {
        assert!(std::fs::create_dir(at(name)).is_ok());
    }
    assert!(std::fs::write(at("tree/deep/file"), "held").is_ok());
    assert!(std::fs::write(at("tree/file"), "four").is_ok());
    assert!(std::fs::write(at("outside/secret"), "roots").is_ok());
    assert!(symlink(at("outside"), at("tree/link")).is_ok());
    let made = std::process::Command::new("mkfifo")
        .arg(at("tree/pipe"))
        .status();
    assert!(made.is_ok_and(|ended| ended.success()));
    let Ok(Source::Directory(tree)) = Source::at(&at("tree")) else {
        unreachable!("the directory was just made")
    };

    let found: Vec<(String, Kind)> = tree
        .entries()
        .unwrap_or_default()
        .into_iter()
        .map(|inside| (inside.name.to_string_lossy().into_owned(), inside.kind))
        .collect();
    assert_eq!(
        found,
        [
            ("deep".to_owned(), Kind::Directory),
            ("file".to_owned(), Kind::File),
            ("link".to_owned(), Kind::Link),
            ("pipe".to_owned(), Kind::Other),
        ]
    );
    assert!(tree.metadata().is_ok_and(|found| found.is_dir()));
    assert_eq!(tree.at(), at("tree"));

    let deep = tree.directory(OsStr::new("deep"));
    assert!(std::fs::rename(at("tree/deep"), at("aside")).is_ok());
    assert!(symlink(at("outside"), at("tree/deep")).is_ok());
    let kept = deep.and_then(|deep| deep.entries()).unwrap_or_default();
    assert_eq!(kept.len(), 1);
    assert!(kept.iter().all(|inside| inside.name == "file"));

    for (name, said) in [
        ("deep", "is a link"),
        ("link", "is a link"),
        ("pipe", "no plain file"),
        ("absent", "No such file"),
    ] {
        let name = OsStr::new(name);
        let (gone_into, opened) = (tree.directory(name), tree.file(name));
        assert!(gone_into.is_err(), "{name:?}");
        assert!(
            opened.is_err_and(|why| why.to_string().contains(said)),
            "{name:?}"
        );
    }
    assert!(tree.file(OsStr::new("file")).is_ok());
}
