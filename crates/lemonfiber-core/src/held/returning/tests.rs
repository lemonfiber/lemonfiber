use std::path::{Path, PathBuf};

use tar::EntryType;

use super::{Differs, compared, given, handed_over, read, replaced};
use crate::copying::Meter;
use crate::held::entries::{Entry, Taken, Tree, measured};

/// A meter nobody reads.
struct Unread;

impl Meter for Unread {
    fn whole(&self, _bytes: u64) {}
    fn writing(&self, _entry: &str) {}
    fn wrote(&self, _bytes: u64) {}
}

/// The two directories of one service.
fn trees() -> Vec<Tree> {
    ["services/sonarr", "mounts/sonarr"]
        .map(|kept_as| Tree {
            kept_as: PathBuf::from(kept_as),
            left_out: Vec::new(),
        })
        .to_vec()
}

/// One entry of a copy.
fn entry(name: &str, size: Option<u64>, user: u64, mode: u32) -> Entry {
    Entry {
        name: PathBuf::from(name),
        size,
        user,
        group: user,
        mode,
    }
}

/// An archive of `entries`, each file filled with as many letters as its size.
fn archive(entries: &[(Entry, EntryType)]) -> Vec<u8> {
    let mut archive = tar::Builder::new(Vec::new());
    for (entry, kind) in entries {
        let size = entry.size.unwrap_or_default();
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(*kind);
        header.set_size(size);
        header.set_uid(entry.user);
        header.set_gid(entry.group);
        header.set_mode(entry.mode);
        header.set_mtime(5);
        let body = vec![b'x'; usize::try_from(size).unwrap_or_default()];
        assert!(
            archive
                .append_data(&mut header, &entry.name, &*body)
                .is_ok()
        );
    }
    archive.into_inner().unwrap_or_default()
}

/// A backup of the whole stack, with one service's part of it among the rest.
fn a_backup() -> Vec<u8> {
    archive(&[
        (
            entry("manifest.json", Some(3), 0, 0o600),
            EntryType::Regular,
        ),
        (
            entry("services/sonarr", None, 1000, 0o2750),
            EntryType::Directory,
        ),
        (
            entry("services/sonarr/db", Some(4), 1000, 0o600),
            EntryType::Regular,
        ),
        (
            entry("services/sonarr/helper", Some(9), 0, 0o6755),
            EntryType::Regular,
        ),
        (
            entry("services/sonarr-two/db", Some(4), 7, 0o600),
            EntryType::Regular,
        ),
        (
            entry("mounts/sonarr", None, 501, 0o755),
            EntryType::Directory,
        ),
    ])
}

/// What of the backup is the service's.
fn the_services() -> Taken {
    read(&mut &*a_backup(), &trees()).unwrap_or_default()
}

#[test]
fn a_copy_goes_back_with_its_owners_and_without_the_bits_that_run_as_somebody_else() {
    let kept = the_services();
    let names: Vec<&Path> = kept.entries.iter().map(|one| one.name.as_path()).collect();
    assert_eq!(
        names,
        [
            "services/sonarr",
            "services/sonarr/db",
            "services/sonarr/helper",
            "mounts/sonarr"
        ]
        .map(Path::new)
    );

    let mut handed = Vec::new();
    assert!(given(&mut &*a_backup(), &trees(), &mut handed, &Unread).is_ok());

    let unpacked = measured(&mut &*handed, &trees()).unwrap_or_default().taken;
    let modes: Vec<u32> = unpacked.entries.iter().map(|one| one.mode).collect();
    assert_eq!(modes, [0o2750, 0o600, 0o755, 0o755]);
    assert_eq!(unpacked.bytes(), 13);
    assert_eq!(compared(&kept, &unpacked), None);
}

#[test]
fn the_first_difference_is_named_with_both_values() {
    let kept = the_services();
    let put = |change: &dyn Fn(&mut Vec<Entry>)| {
        let mut handed = Vec::new();
        assert!(given(&mut &*a_backup(), &trees(), &mut handed, &Unread).is_ok());
        let mut found = measured(&mut &*handed, &trees()).unwrap_or_default().taken;
        change(&mut found.entries);
        compared(&kept, &found)
    };
    let database = |kept: &str, found: &str| {
        Some(Differs {
            name: PathBuf::from("services/sonarr/db"),
            kept: kept.to_owned(),
            found: found.to_owned(),
        })
    };
    let ours = "a file of 4 bytes of 1000:1000 with mode 0600";
    let of_db = |entries: &mut Vec<Entry>, change: &dyn Fn(&mut Entry)| {
        entries
            .iter_mut()
            .filter(|one| one.name.ends_with("db"))
            .for_each(change);
    };

    assert_eq!(
        put(&|entries| of_db(entries, &|one| one.user = 0)),
        database(ours, "a file of 4 bytes of 0:1000 with mode 0600")
    );
    assert_eq!(
        put(&|entries| of_db(entries, &|one| one.group = 0)),
        database(ours, "a file of 4 bytes of 1000:0 with mode 0600")
    );
    assert_eq!(
        put(&|entries| of_db(entries, &|one| one.mode = 0o4600)),
        database(ours, "a file of 4 bytes of 1000:1000 with mode 4600")
    );
    assert_eq!(
        put(&|entries| of_db(entries, &|one| one.size = Some(3))),
        database(ours, "a file of 3 bytes of 1000:1000 with mode 0600")
    );
    assert_eq!(
        put(&|entries| entries.retain(|one| !one.name.ends_with("db"))),
        database(ours, "nothing")
    );
    assert_eq!(
        put(&|entries| entries.push(entry("services/sonarr/new", None, 1, 0o755))),
        Some(Differs {
            name: PathBuf::from("services/sonarr/new"),
            kept: "nothing".to_owned(),
            found: "a directory of 1:1 with mode 0755".to_owned(),
        })
    );
}

#[test]
fn a_link_where_a_copy_was_unpacked_is_a_difference() {
    let kept = the_services();
    let found = Taken {
        apart: vec![PathBuf::from("services/sonarr/shortcut")],
        ..the_services()
    };
    assert_eq!(
        compared(&kept, &found),
        Some(Differs {
            name: PathBuf::from("services/sonarr/shortcut"),
            kept: "nothing".to_owned(),
            found: "neither a file nor a directory".to_owned(),
        })
    );
}

#[test]
fn every_directory_and_no_file_is_handed_over_to_be_emptied() {
    let mut held = the_services();
    held.entries.push(entry("elsewhere", None, 0, 0o700));
    let mut handed = Vec::new();

    assert!(handed_over(&held, &trees(), (501, 20), &mut handed).is_ok());

    let given = measured(&mut &*handed, &trees()).unwrap_or_default().taken;
    let theirs = |name: &str| Entry {
        group: 20,
        ..entry(name, None, 501, 0o700)
    };
    assert_eq!(
        given.entries,
        [theirs("services/sonarr"), theirs("mounts/sonarr")]
    );
}

#[test]
fn an_archive_that_is_not_one_of_ours_is_refused_before_anything_is_handed_over() {
    let link = archive(&[(
        entry("services/sonarr/db", None, 0, 0o600),
        EntryType::Symlink,
    )]);
    let mut climbing = tar::Header::new_gnu();
    climbing.set_size(0);
    let name = b"services/sonarr/../../etc/passwd";
    if let Some(field) = climbing.as_old_mut().name.get_mut(..name.len()) {
        field.copy_from_slice(name);
    }
    climbing.set_cksum();
    let mut hostile = tar::Builder::new(Vec::new());
    assert!(hostile.append(&climbing, std::io::empty()).is_ok());
    let hostile = hostile.into_inner().unwrap_or_default();

    for (archive, said) in [(link, "is a Symlink"), (hostile, "climbs out")] {
        let refused = read(&mut &*archive, &trees()).err();
        assert!(refused.is_some_and(|error| error.to_string().contains(said)));
        let mut handed = Vec::new();
        assert!(given(&mut &*archive, &trees(), &mut handed, &Unread).is_err());
    }
}

#[test]
fn a_file_of_no_tree_of_the_service_is_not_written() {
    for (name, count) in [("services/sonarr/db", 1), ("services/radarr/db", 0)] {
        let mut into = Vec::new();

        let written = replaced(
            &entry(name, Some(4), 7, 0o600),
            b"rows",
            &trees(),
            5,
            &mut into,
        );

        assert!(written.is_ok(), "{name}: {written:?}");
        let mut archive = tar::Archive::new(into.as_slice());
        let entries = archive.entries().map(Iterator::count);
        assert_eq!(entries.ok(), Some(count), "{name}");
    }
}

/// A copy with a name a switch gives at the top of a directory is none lemonfiber made: put
/// back into a mount point, it would lie where the switch keeps its own.
#[test]
fn an_entry_with_a_reserved_name_is_refused() {
    let files = [
        ".switching",
        ".switching.writing",
        ".replaced/db",
        ".restoring/x",
        ".kept-7/x",
        ".Replaced/db",
    ];
    for name in files {
        let name = format!("services/sonarr/{name}");
        let planted = archive(&[(entry(&name, Some(4), 1000, 0o600), EntryType::Regular)]);

        let refused = read(&mut &*planted, &trees()).err();
        let given = given(&mut &*planted, &trees(), &mut Vec::new(), &Unread).err();

        for refused in [refused, given] {
            let said = refused.map(|why| why.to_string()).unwrap_or_default();
            assert!(
                said.contains(&name) && said.contains("only a restore gives"),
                "{said}"
            );
        }
    }
    let deep = archive(&[(
        entry("services/sonarr/deep/.switching", Some(4), 1000, 0o600),
        EntryType::Regular,
    )]);
    assert!(read(&mut &*deep, &trees()).is_ok());
}
