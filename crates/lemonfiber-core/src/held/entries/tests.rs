use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lemonfiber_fixtures::scratch::Scratch;
use tar::EntryType;

use super::{Entry, Measured, copied, holds, measured};
use crate::copying::Meter;

/// What a copy told of its bytes.
#[derive(Default)]
struct Told(Mutex<(Vec<String>, u64)>);

impl Meter for Told {
    fn whole(&self, _bytes: u64) {}

    fn writing(&self, entry: &str) {
        if let Ok(mut told) = self.0.lock() {
            told.0.push(entry.to_owned());
        }
    }

    fn wrote(&self, bytes: u64) {
        if let Ok(mut told) = self.0.lock() {
            told.1 += bytes;
        }
    }
}

/// An archive as the engine makes one: each entry by its name, what it is, its owner and
/// mode, and its content or the name it stands for.
fn engines(entries: &[(&str, EntryType, u64, u32, &str)]) -> Vec<u8> {
    let mut archive = tar::Builder::new(Vec::new());
    for (name, kind, user, mode, text) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(*kind);
        header.set_uid(*user);
        header.set_gid(user + 1);
        header.set_mode(*mode);
        header.set_mtime(77);
        header.set_size(0);
        let added = if matches!(kind, EntryType::Link | EntryType::Symlink) {
            archive.append_link(&mut header, name, text)
        } else {
            header.set_size(text.len() as u64);
            archive.append_data(&mut header, name, text.as_bytes())
        };
        assert!(added.is_ok(), "{name}: {added:?}");
    }
    archive.into_inner().unwrap_or_default()
}

/// What a copy calls the directories of one service.
fn trees() -> Vec<PathBuf> {
    ["mounts/sonarr", "services/sonarr"]
        .map(PathBuf::from)
        .to_vec()
}

const FILE: EntryType = EntryType::Regular;
const DIRECTORY: EntryType = EntryType::Directory;

/// What a service that keeps one of everything looks like from the engine.
fn a_service() -> Vec<u8> {
    engines(&[
        ("trees/", DIRECTORY, 0, 0o755, ""),
        ("trees/0/", DIRECTORY, 501, 0o755, ""),
        ("trees/0/helper", FILE, 0, 0o4755, "runs"),
        ("trees/1/", DIRECTORY, 1000, 0o2750, ""),
        ("trees/1/db", FILE, 1000, 0o600, "rows"),
        ("trees/1/again", EntryType::Link, 1000, 0o600, "trees/1/db"),
        ("trees/1/shortcut", EntryType::Symlink, 1000, 0o777, "db"),
    ])
}

/// One entry of a copy, whose group is one above its owner.
fn entry(name: &str, size: Option<u64>, user: u64, mode: u32) -> Entry {
    Entry {
        name: PathBuf::from(name),
        size,
        user,
        group: user + 1,
        mode,
    }
}

/// `archive` measured, and then copied as it was measured, into an archive of its own.
fn kept(name: &str, archive: &[u8], measured: &Measured, told: &Told) -> std::io::Result<Vec<u8>> {
    let spool = Scratch::new(name);
    let mut into = tar::Builder::new(Vec::new());
    copied(
        &mut &*archive,
        &trees(),
        measured,
        spool.path(),
        &mut into,
        told,
    )?;
    into.into_inner()
}

#[test]
fn a_copy_names_each_file_with_its_owner_and_what_is_in_no_copy() {
    let found = measured(&mut &*a_service(), &trees()).unwrap_or_default();

    assert_eq!(
        found.taken.entries,
        [
            entry("mounts/sonarr", None, 501, 0o755),
            entry("mounts/sonarr/helper", Some(4), 0, 0o4755),
            entry("services/sonarr", None, 1000, 0o2750),
            entry("services/sonarr/db", Some(4), 1000, 0o600),
            entry("services/sonarr/again", Some(4), 1000, 0o600),
        ]
    );
    assert_eq!(found.taken.apart, [Path::new("services/sonarr/shortcut")]);
    assert_eq!(found.taken.bytes(), 12);
    let raised: Vec<&Path> = found
        .taken
        .entries
        .iter()
        .filter(|entry| entry.is_raised())
        .map(|entry| entry.name.as_path())
        .collect();
    assert_eq!(raised, [Path::new("mounts/sonarr/helper")]);
}

#[test]
fn a_copy_holds_plain_files_with_the_content_under_each_name() {
    let archive = a_service();
    let found = measured(&mut &*archive, &trees()).unwrap_or_default();
    let told = Told::default();

    let copy = kept("content", &archive, &found, &told).unwrap_or_default();

    let mut read = Vec::new();
    for entry in tar::Archive::new(&*copy).entries().into_iter().flatten() {
        let Ok(mut entry) = entry else {
            unreachable!("the copy reads back")
        };
        let mut text = String::new();
        assert!(entry.read_to_string(&mut text).is_ok());
        let header = entry.header();
        assert_eq!(header.mtime().ok(), Some(77));
        assert!(matches!(header.entry_type(), FILE | DIRECTORY));
        read.push((
            entry
                .path()
                .map(std::borrow::Cow::into_owned)
                .unwrap_or_default(),
            header.uid().unwrap_or_default(),
            header.mode().unwrap_or_default(),
            text,
        ));
    }
    let row = |name: &str, user: u64, mode: u32, text: &str| {
        (PathBuf::from(name), user, mode, text.to_owned())
    };
    assert_eq!(
        read,
        [
            row("mounts/sonarr", 501, 0o755, ""),
            row("mounts/sonarr/helper", 0, 0o4755, "runs"),
            row("services/sonarr", 1000, 0o2750, ""),
            row("services/sonarr/db", 1000, 0o600, "rows"),
            row("services/sonarr/again", 1000, 0o600, "rows"),
        ]
    );
    let (names, bytes) = told.0.into_inner().unwrap_or_default();
    assert_eq!(names.len(), 5);
    assert_eq!(bytes, found.taken.bytes());
}

#[test]
fn a_file_that_changes_between_the_reading_and_the_copy_stops_it() {
    let before = [
        ("trees/0/", DIRECTORY, 501, 0o755, ""),
        ("trees/1/", DIRECTORY, 1000, 0o755, ""),
        ("trees/1/db", FILE, 1000, 0o600, "rows"),
    ];
    let found = measured(&mut &*engines(&before), &trees()).unwrap_or_default();
    for (name, after) in [
        (
            "grown",
            engines(&[
                before[0],
                before[1],
                ("trees/1/db", FILE, 1000, 0o600, "more rows"),
            ]),
        ),
        (
            "handed-over",
            engines(&[before[0], before[1], ("trees/1/db", FILE, 0, 0o600, "rows")]),
        ),
        ("gone", engines(&[before[0], before[1]])),
    ] {
        let refused = kept(name, &after, &found, &Told::default()).err();
        assert_eq!(
            refused.map(|error| error.to_string()).as_deref(),
            Some("services/sonarr/db changed while it was copied"),
            "{name}"
        );
    }
}

#[test]
fn what_was_not_asked_for_and_a_name_of_nothing_are_refused() {
    let mut climbing = tar::Header::new_gnu();
    climbing.set_size(0);
    climbing.set_entry_type(FILE);
    let name = b"trees/0/../../etc/passwd";
    if let Some(field) = climbing.as_old_mut().name.get_mut(..name.len()) {
        field.copy_from_slice(name);
    }
    climbing.set_cksum();
    let mut hostile = tar::Builder::new(Vec::new());
    assert!(hostile.append(&climbing, std::io::empty()).is_ok());

    for (archive, said) in [
        (
            engines(&[("etc/passwd", FILE, 0, 0o644, "")]),
            "was not asked for",
        ),
        (
            engines(&[("trees/2/x", FILE, 0, 0o644, "")]),
            "was not asked for",
        ),
        (
            hostile.into_inner().unwrap_or_default(),
            "was not asked for",
        ),
        (
            engines(&[("trees/0/x", EntryType::Link, 0, 0o644, "trees/0/y")]),
            "without its content",
        ),
        (
            engines(&[("trees/0/x", EntryType::Link, 0, 0o644, "etc/passwd")]),
            "was not asked for",
        ),
    ] {
        let refused = measured(&mut &*archive, &trees()).err();
        assert!(
            refused.is_some_and(|error| error.to_string().contains(said)),
            "{said}"
        );
    }
}

/// An archive that does not hold the directory asked for says nothing of what is in it.
#[test]
fn an_archive_without_the_directory_asked_for_is_no_empty_one() {
    let one = [PathBuf::from("services/sonarr")];
    let empty = engines(&[("trees/", DIRECTORY, 0, 0o755, "")]);
    let bare = engines(&[("trees/0/", DIRECTORY, 0, 0o755, "")]);
    let directories = engines(&[
        ("trees/0/", DIRECTORY, 0, 0o755, ""),
        ("trees/0/covers/", DIRECTORY, 0, 0o755, ""),
    ]);
    let filled = engines(&[
        ("trees/0/", DIRECTORY, 0, 0o755, ""),
        ("trees/0/db", FILE, 0, 0o600, "rows"),
    ]);

    assert!(measured(&mut &*empty, &one).is_err());
    assert!(holds(&mut &*empty, &one, true).is_err());
    for (archive, any, file) in [
        (&bare, false, false),
        (&directories, true, false),
        (&filled, true, true),
    ] {
        assert_eq!(holds(&mut &**archive, &one, false).ok(), Some(any));
        assert_eq!(holds(&mut &**archive, &one, true).ok(), Some(file));
    }
}
