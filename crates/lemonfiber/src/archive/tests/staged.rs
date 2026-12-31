//! What a restore stages of an archive beside what it is to replace, and every archive it
//! refuses with nothing left of it.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flate2::write::GzEncoder;
use lemonfiber_core::archive::{Beside, Fault, Reader};
use lemonfiber_core::backup::{self, Area, Grounds, Scope};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::copying::Meter;
use lemonfiber_core::held::switching::Place;
use lemonfiber_fixtures::scratch::Scratch;

use super::{forge, install, regular, scratch, unmetered, write_file};
use crate::archive::staging::has_room;
use crate::archive::unpack::{remove_any, unpacking};
use crate::archive::Tar;

/// The moment everything here is set aside at.
const TIME: u64 = 7;

/// What an archive is forged with.
type Forging<'a> = &'a mut tar::Builder<GzEncoder<File>>;

/// An install called `name`, and an archive `built` beside it.
fn archived(name: &str, built: impl FnOnce(Forging<'_>)) -> (Scratch, Paths, PathBuf) {
    let root = scratch(name);
    let paths = install(&root);
    let dest = root.join("forged.tar.gz");
    assert!(forge(&dest, built).is_some(), "{name}");
    (root, paths, dest)
}

/// The areas a restore of everything writes over `paths`.
fn everywhere(paths: &Paths) -> Vec<Area> {
    backup::destinations(&Grounds::carried(paths))
}

/// The areas a restore of the one service `sonarr` writes.
fn of_sonarr(paths: &Paths) -> Vec<Area> {
    let scope = Scope::Service {
        name: "sonarr".to_owned(),
    };
    backup::restored_areas(&Grounds::carried(paths), &scope)
}

/// What staging the archive at `dest` for `areas` came to.
async fn staged(dest: &Path, areas: &[Area]) -> Result<Beside, Fault> {
    Tar.staged(dest, areas, TIME, unmetered()).await
}

/// An entry of `kind` called `name`, with no content.
fn bare(builder: Forging<'_>, kind: tar::EntryType, name: &str) {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(0);
    header.set_mode(0o700);
    header.set_cksum();
    let _ = builder.append_data(&mut header, name, std::io::empty());
}

/// Every copy left beside what a restore over `paths` replaces.
fn left(paths: &Paths) -> Vec<PathBuf> {
    everywhere(paths)
        .into_iter()
        .map(|area| Place::merged(area.target).staged())
        .filter(|staged| staged.symlink_metadata().is_ok())
        .collect()
}

#[tokio::test]
async fn what_is_not_a_services_own_is_staged_inside_its_target_and_the_rest_is_named() {
    let (_root, paths, dest) = archived("staged-beside", |builder| {
        bare(builder, tar::EntryType::Directory, "./");
        regular(builder, "./config/.env", b"DATA_ROOT=/srv/new\n");
        regular(builder, "config/deep/within/notes", b"kept");
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
        regular(builder, "services/My Notes/todo", b"rest");
        regular(builder, "mounts/caddy/site/Caddyfile", b"respond ok");
        regular(builder, "stack/compose.yaml", b"services: {restored: {}}");
    });

    let staged = staged(&dest, &everywhere(&paths)).await;

    let Ok(staged) = staged else {
        unreachable!("a sound archive is staged: {staged:?}")
    };
    let served: Vec<&str> = staged.served.iter().map(String::as_str).collect();
    assert_eq!(served, ["caddy", "sonarr"]);
    let config = paths.config_dir().to_path_buf();
    let places: Vec<&Path> = staged.places.iter().map(Place::at).collect();
    assert_eq!(
        places,
        [paths.service_config(), paths.stack(), config.clone()],
        "the configuration is switched last"
    );
    let read = |at: PathBuf| fs::read_to_string(at).ok();
    for (at, text) in [
        (config.join(".restoring/.env"), "DATA_ROOT=/srv/new\n"),
        (config.join(".restoring/deep/within/notes"), "kept"),
        (
            paths.service_config().join(".restoring/My Notes/todo"),
            "rest",
        ),
        (
            paths.stack().join(".restoring/compose.yaml"),
            "services: {restored: {}}",
        ),
        (paths.env_file(), "DATA_ROOT=/srv/media\n"),
    ] {
        assert_eq!(read(at.clone()).as_deref(), Some(text), "{}", at.display());
    }
    assert!(!paths.service_config().join(".restoring/sonarr").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_staged_here_is_its_owners_alone_whatever_the_archive_says() {
    use std::os::unix::fs::PermissionsExt as _;
    let (_root, paths, dest) = archived("staged-mode", |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.set_mode(0o666);
        let _ = builder.append_data(&mut header, "config/.env", &b"x"[..]);
    });

    assert!(staged(&dest, &everywhere(&paths)).await.is_ok());

    let copy = paths.config_dir().join(".restoring/.env");
    let mode = fs::metadata(copy).map(|meta| meta.permissions().mode() & 0o777);
    assert_eq!(mode.ok(), Some(0o600));
}

/// Each entry no restore writes is refused by name with nothing left of the copy, however much
/// of it was staged before.
#[tokio::test]
async fn an_entry_that_may_not_be_written_refuses_the_whole_archive() {
    let linked = |builder: Forging<'_>, name: &str| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        let _ = builder.append_link(&mut header, name, "/etc/passwd");
    };
    let one = false;
    let all = true;
    for (which, entry, said, whole) in [
        ("area", "secrets/leak", "outside every area", all),
        (
            "sibling",
            "services/radarr/config.xml",
            "outside every area",
            one,
        ),
        (
            "prefix",
            "services/sonarr-other/x",
            "outside every area",
            one,
        ),
        ("settings", "config/.env", "outside every area", one),
        (
            "twice",
            "stack/config/sonarr/x",
            "another area is restored",
            all,
        ),
        (
            "mounted",
            "stack/mounts/caddy/x",
            "another area is restored",
            all,
        ),
        (
            "flat",
            "services/sonarr",
            "service's own directory belongs",
            one,
        ),
        ("link", "config/link", "Symlink", all),
        ("record", "config/.switching", "only a restore gives", all),
        ("aside", "config/.replaced/x", "only a restore gives", all),
        ("cased", "config/.Replaced/x", "only a restore gives", all),
    ] {
        let (_root, paths, dest) = archived(&format!("staged-refused-{which}"), |builder| {
            regular(builder, "services/sonarr/config.xml", b"<Restored/>");
            if whole {
                regular(builder, "config/baseline.json", b"{}");
            }
            if which == "link" {
                linked(builder, entry);
            } else {
                regular(builder, entry, b"stray");
            }
        });
        let areas = if whole {
            everywhere(&paths)
        } else {
            of_sonarr(&paths)
        };

        let refused = staged(&dest, &areas).await;

        let Err(fault) = refused else {
            unreachable!("{which}: a stray entry is not staged")
        };
        assert_eq!(fault.refused.as_deref(), Some(entry), "{which}");
        assert!(fault.message.contains(said), "{which}: {}", fault.message);
        assert_eq!(left(&paths), Vec::<PathBuf>::new(), "{which}");
    }
}

/// `tar` refuses to write a name that climbs, so it is put in the header's own bytes, as an
/// archive another program made could carry it.
#[tokio::test]
async fn an_entry_that_climbs_out_of_its_area_is_refused() {
    let (_root, paths, dest) = archived("staged-climbing", |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_size(5);
        header.set_mode(0o600);
        let name = b"../../etc/passwd";
        if let Some(slot) = header.as_old_mut().name.get_mut(..name.len()) {
            slot.copy_from_slice(name);
        }
        header.set_cksum();
        let _ = builder.append(&header, &b"pwned"[..]);
    });

    let refused = staged(&dest, &everywhere(&paths)).await;

    assert!(refused.is_err_and(|fault| fault.message.contains("outside its area")));
}

#[tokio::test]
async fn an_archive_cut_short_or_holding_no_file_is_refused_as_unreadable() {
    let (root, paths, whole) = archived("staged-cut", |builder| {
        regular(builder, "config/notes", "x".repeat(64 * 1024).as_bytes());
        regular(builder, "stack/compose.yaml", b"services: {}");
    });
    let bytes = fs::read(&whole).unwrap_or_default();
    let cut = root.join("cut.tar.gz");
    assert!(fs::write(&cut, bytes.get(..bytes.len() / 2).unwrap_or_default()).is_ok());
    let hollow = root.join("hollow.tar.gz");
    let _ = forge(&hollow, |builder| {
        bare(builder, tar::EntryType::Directory, "services/sonarr");
        bare(builder, tar::EntryType::Directory, "config");
    });
    let short = root.join("short.tar.gz");
    let _ = forge(&short, |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_size(4096);
        header.set_mode(0o600);
        let _ = header.set_path("config/.env");
        header.set_cksum();
        let _ = builder.append(&header, &b"short"[..]);
    });

    for archive in [cut, hollow, short, root.join("nothing.tar.gz")] {
        let refused = staged(&archive, &everywhere(&paths)).await;

        assert!(
            refused.is_err_and(|fault| !fault.writing && fault.refused.is_none()),
            "{}",
            archive.display()
        );
        assert_eq!(left(&paths), Vec::<PathBuf>::new());
    }
}

#[tokio::test]
async fn a_target_that_cannot_be_written_is_a_fault_writing_this_machine() {
    let (_root, paths, dest) = archived("staged-unwritable", |builder| {
        regular(builder, "stack/compose.yaml", b"services: {}");
        regular(builder, "config/deep", b"a file");
        regular(builder, "config/deep/er", b"beneath a file");
    });

    let refused = staged(&dest, &everywhere(&paths)).await;

    assert!(refused.is_err_and(|fault| fault.writing));
    assert_eq!(left(&paths), Vec::<PathBuf>::new());

    assert!(fs::remove_dir_all(paths.config_dir()).is_ok());
    write_file(paths.config_dir(), "not a directory");
    let refused = staged(&dest, &everywhere(&paths)).await;
    assert!(refused.is_err_and(|fault| fault.writing));
}

#[test]
fn an_archive_larger_than_what_is_free_is_refused_with_both_figures() {
    let root = scratch("staged-roomless");

    assert!(has_room(&root, 0).is_ok());
    let refused = has_room(&root, u64::MAX);

    let said = format!("needs {} bytes", u64::MAX);
    assert!(refused.is_err_and(|fault| fault.writing && fault.message.contains(&said)));
}

/// What a restore that was cut off had only staged goes, and what it had replaced is kept.
#[tokio::test]
async fn what_a_restore_that_was_cut_off_left_is_put_right_first() {
    let (_root, paths, dest) = archived("staged-left", |builder| {
        regular(builder, "config/.env", b"NEW=1\n");
    });
    write_file(&paths.config_dir().join(".restoring/half"), "a copy");
    write_file(&paths.config_dir().join(".replaced/only"), "the only one");

    let staged = staged(&dest, &everywhere(&paths)).await;

    let kept = paths.config_dir().join(format!(".kept-{TIME}"));
    assert_eq!(staged.map(|staged| staged.earlier), Ok(vec![kept.clone()]));
    assert!(kept.join("only").exists());
    assert!(!paths.config_dir().join(".restoring/half").exists());
}

#[test]
fn an_archive_is_opened_from_its_beginning_each_time() {
    let (_root, _, dest) = archived("staged-opened", |builder| {
        regular(builder, "config/.env", b"NEW=1\n");
    });
    let opening = Tar.opening(&dest);

    for _ in 0..2 {
        let mut read = Vec::new();
        let opened = opening().and_then(|mut from| std::io::copy(&mut from, &mut read));
        assert!(opened.is_ok_and(|bytes| bytes > 0));
    }
    assert!(Tar.opening(Path::new("/lemonfiber/no/such"))().is_err());
}

/// An archive that names an area as a file is refused.
#[tokio::test]
async fn a_file_where_an_area_belongs_is_refused() {
    let (_root, paths, dest) = archived("staged-area-file", |builder| {
        regular(builder, "config", b"a file");
    });

    let refused = staged(&dest, &everywhere(&paths)).await;

    assert!(refused.is_err_and(|fault| fault.message.contains("where an area belongs")));
}

/// A file, a directory and nothing at all are each gone afterwards.
#[test]
fn whatever_lies_at_a_path_is_removed() {
    let root = scratch("removed-any");
    write_file(&root.join("file"), "text");
    write_file(&root.join("directory/within"), "text");

    for name in ["file", "directory", "nothing"] {
        let at = root.join(name);
        assert!(remove_any(&at).is_ok() && !at.exists(), "{name}");
    }
}

/// A stream that cannot be read is the archive's fault, and anything else this machine's.
#[test]
fn a_failure_to_unpack_is_told_from_an_archive_that_does_not_read() {
    use std::io::ErrorKind::{PermissionDenied, StorageFull, UnexpectedEof};

    for (kind, writing) in [
        (UnexpectedEof, false),
        (StorageFull, true),
        (PermissionDenied, true),
    ] {
        assert_eq!(unpacking(kind.into()).writing, writing, "{kind:?}");
    }
}

/// A meter that keeps each entry it is told of, says so, and goes on once it is let.
struct Halting {
    entries: Mutex<Vec<String>>,
    told: tokio::sync::Notify,
    let_on: Mutex<Receiver<()>>,
}

impl Meter for Halting {
    fn whole(&self, _: u64) {}

    fn writing(&self, entry: &str) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.push(entry.to_owned());
        }
        self.told.notify_one();
        let _ = self.let_on.lock().map(|let_on| let_on.recv());
    }

    fn wrote(&self, _: u64) {}
}

/// A restore that is ended while it unpacks writes no further entry, and leaves none of the copy.
#[tokio::test]
async fn unpacking_that_nobody_waits_for_any_more_stops_before_the_next_entry() {
    let (_root, paths, dest) = archived("staged-ended", |builder| {
        regular(builder, "config/first", b"one");
        regular(builder, "config/second", b"two");
    });
    let (go_on, let_on) = channel();
    let meter = Arc::new(Halting {
        entries: Mutex::default(),
        told: tokio::sync::Notify::new(),
        let_on: Mutex::new(let_on),
    });
    let areas = everywhere(&paths);

    let ended = tokio::select! {
        _ = Tar.staged(&dest, &areas, TIME, Arc::clone(&meter) as Arc<dyn Meter>) => false,
        () = meter.told.notified() => true,
    };
    drop(go_on);
    for _ in 0..500 {
        if Arc::strong_count(&meter) == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    assert!(ended && Arc::strong_count(&meter) == 1);
    let entries = meter.entries.lock().map(|entries| entries.clone());
    assert_eq!(entries.unwrap_or_default(), ["config/first"]);
    assert_eq!(left(&paths), Vec::<PathBuf>::new());
}
