//! What an unpacking refuses before it moves anything over what it restores, and what it
//! says of a refusal once it had.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use lemonfiber_core::archive::{Fault, Reader, Ready};
use lemonfiber_core::backup::{self, Grounds, Scope};
use lemonfiber_core::config::paths::Paths;

use super::{forge, install, regular, scratch, unmetered, write_file};
use crate::archive::Tar;

/// What runs before the commit, and whether it ran.
fn watched() -> (Ready, Arc<AtomicBool>) {
    let ran = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&ran);
    let ready: Ready = Box::new(move || {
        seen.store(true, Ordering::SeqCst);
        Ok(())
    });
    (ready, ran)
}

/// What `paths` holds of the service, the stack and the baseline.
fn held(paths: &Paths) -> [Option<String>; 3] {
    [
        paths.service_config().join("sonarr/config.xml"),
        paths.stack().join("compose.yaml"),
        paths.config_dir().join("baseline.json"),
    ]
    .map(|path| fs::read_to_string(path).ok())
}

/// What `paths` held when [`install`] laid it out, with a baseline.
fn as_installed() -> [Option<String>; 3] {
    ["<Config/>", "services: {}", "current"].map(|text| Some(text.to_owned()))
}

/// The areas a restore of the one service `sonarr` writes.
fn of_sonarr(paths: &Paths) -> Vec<(String, std::path::PathBuf)> {
    backup::restored_areas(
        &Grounds::carried(paths),
        &Scope::Service {
            name: "sonarr".to_owned(),
        },
    )
}

#[tokio::test]
async fn an_archive_cut_short_is_refused_before_anything_is_moved() {
    let root = scratch("refused-truncated");
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let whole = root.join("whole.tar.gz");
    let _ = forge(&whole, |builder| {
        regular(
            builder,
            "services/sonarr/config.xml",
            "x".repeat(64 * 1024).as_bytes(),
        );
        regular(builder, "stack/compose.yaml", b"services: {restored: {}}");
    });
    let Ok(bytes) = fs::read(&whole) else {
        unreachable!("the archive was written")
    };
    let cut = root.join("cut.tar.gz");
    assert!(fs::write(&cut, bytes.get(..bytes.len() / 2).unwrap_or_default()).is_ok());
    let (ready, ran) = watched();
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

    let unpacked = Tar.extract_when(&cut, &targets, unmetered(), ready).await;

    let Err(fault) = unpacked else {
        unreachable!("an archive cut short is not unpacked")
    };
    assert!(!fault.committed);
    assert_eq!(fault.refused, None);
    assert!(!ran.load(Ordering::SeqCst));
    assert_eq!(held(&paths), as_installed());
}

#[tokio::test]
async fn a_link_is_refused_before_anything_is_moved_and_one_outside_the_service_as_outside() {
    for (name, entry, said) in [
        ("refused-link-within", "services/sonarr/link", "Symlink"),
        (
            "refused-link-beside",
            "services/radarr/link",
            "outside every area",
        ),
    ] {
        let root = scratch(name);
        let paths = install(&root);
        write_file(&paths.config_dir().join("baseline.json"), "current");
        let dest = root.join("linked.tar.gz");
        let _ = forge(&dest, |builder| {
            regular(builder, "services/sonarr/config.xml", b"<Restored/>");
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_size(0);
            let _ = builder.append_link(&mut header, entry, "/etc/passwd");
        });
        let (ready, ran) = watched();

        let unpacked = Tar
            .extract_when(&dest, &of_sonarr(&paths), unmetered(), ready)
            .await;

        let Err(fault) = unpacked else {
            unreachable!("{name}: a link is not unpacked")
        };
        assert!(!fault.committed, "{name}");
        assert_eq!(fault.refused.as_deref(), Some(entry), "{name}");
        assert!(fault.message.contains(said), "{name}");
        assert!(!ran.load(Ordering::SeqCst), "{name}");
        assert_eq!(held(&paths), as_installed(), "{name}");
    }
}

/// A file named as the area itself lands nowhere in it, so the archive is refused as one that
/// cannot be read.
#[tokio::test]
async fn an_area_that_is_a_file_is_refused_before_anything_is_moved() {
    let root = scratch("refused-area");
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let dest = root.join("area.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "config", b"restored");
    });
    let (ready, ran) = watched();
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

    let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

    assert!(unpacked.is_err_and(|fault| !fault.committed));
    assert!(!ran.load(Ordering::SeqCst));
    assert_eq!(held(&paths), as_installed());
}

/// Each staging inside the targets of `paths`.
fn stagings(paths: &Paths) -> Vec<std::path::PathBuf> {
    [
        paths.service_config(),
        paths.stack(),
        paths.config_dir().to_path_buf(),
    ]
    .iter()
    .flat_map(|target| crate::archive::stagings(target))
    .collect()
}

#[tokio::test]
async fn a_commit_that_fails_before_it_moves_anything_says_where_it_could_not_write() {
    let root = scratch("refused-uncommitted");
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let dest = root.join("whole.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
        regular(builder, "stack/compose.yaml", b"services: {restored: {}}");
    });
    let forgotten = paths.config_dir().join("baseline.json");
    let blocking = paths.service_config().join("sonarr.replaced");
    let ready: Ready = Box::new(move || {
        write_file(&blocking.join("inside"), "in the way");
        fs::write(&forgotten, "forgotten").map_err(|_| Fault::new("unwritten"))
    });
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

    let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

    let Err(fault) = unpacked else {
        unreachable!("what cannot be moved aside is not committed over")
    };
    assert!(!fault.committed);
    assert!(fault.writing);
    let named = paths.service_config().join("sonarr").display().to_string();
    assert!(fault.message.contains(&named));
    let [service, stack, baseline] = held(&paths);
    assert_eq!(service.as_deref(), Some("<Config/>"));
    assert_eq!(stack.as_deref(), Some("services: {}"));
    assert_eq!(baseline.as_deref(), Some("forgotten"));
    assert_eq!(stagings(&paths), Vec::<std::path::PathBuf>::new());
}

#[tokio::test]
async fn an_aside_a_stopped_restore_left_is_not_deleted_but_refused_before_what_runs_first() {
    let root = scratch("refused-aside");
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let aside = paths.service_config().join("sonarr.replaced");
    write_file(&aside.join("config.xml"), "<Only/>");
    let dest = root.join("one.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
    });
    let (ready, ran) = watched();

    let unpacked = Tar
        .extract_when(&dest, &of_sonarr(&paths), unmetered(), ready)
        .await;

    let Err(fault) = unpacked else {
        unreachable!("a restore over a stopped restore's aside is not committed")
    };
    assert!(!fault.committed);
    assert!(!fault.writing);
    let named = aside.display().to_string();
    assert_eq!(fault.left.as_deref(), Some(named.as_str()));
    assert!(fault.message.contains("sonarr.replaced"));
    assert!(!ran.load(Ordering::SeqCst));
    let kept = fs::read_to_string(aside.join("config.xml"));
    assert_eq!(kept.ok().as_deref(), Some("<Only/>"));
    assert_eq!(held(&paths), as_installed());
    assert_eq!(stagings(&paths), Vec::<std::path::PathBuf>::new());
}

#[tokio::test]
async fn an_entry_that_cannot_be_unpacked_is_a_fault_reading_the_archive_or_writing_this_machine() {
    for (name, writing) in [("refused-short", false), ("refused-shadowed", true)] {
        let root = scratch(name);
        let paths = install(&root);
        write_file(&paths.config_dir().join("baseline.json"), "current");
        let dest = root.join("entry.tar.gz");
        let _ = forge(&dest, |builder| {
            if writing {
                regular(builder, "services/sonarr/shadowed/config.xml", b"<Below/>");
                regular(builder, "services/sonarr/shadowed", b"<Over/>");
            } else {
                let mut header = tar::Header::new_gnu();
                header.set_size(4096);
                header.set_mode(0o600);
                let _ = header.set_path("services/sonarr/config.xml");
                header.set_cksum();
                let _ = builder.append(&header, &b"short"[..]);
            }
        });
        let (ready, ran) = watched();

        let unpacked = Tar
            .extract_when(&dest, &of_sonarr(&paths), unmetered(), ready)
            .await;

        let Err(fault) = unpacked else {
            unreachable!("{name}: the entry is not unpacked")
        };
        assert_eq!(fault.writing, writing, "{name}: {}", fault.message);
        assert!(!fault.committed, "{name}");
        assert!(!ran.load(Ordering::SeqCst), "{name}");
        assert_eq!(held(&paths), as_installed(), "{name}");
    }
}

#[tokio::test]
async fn an_area_that_is_not_a_directory_is_refused_before_anything_is_moved() {
    let root = scratch("refused-not-a-directory");
    let paths = install(&root);
    let dest = root.join("whole.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
        regular(builder, "config/baseline.json", b"archived");
    });
    assert!(fs::remove_dir_all(paths.config_dir()).is_ok());
    write_file(paths.config_dir(), "not a directory");
    let (ready, ran) = watched();
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

    let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

    assert!(unpacked.is_err_and(|fault| fault.writing && !fault.committed));
    assert!(!ran.load(Ordering::SeqCst));
    let [service, ..] = held(&paths);
    assert_eq!(service.as_deref(), Some("<Config/>"));
}

#[tokio::test]
async fn an_entry_of_the_stack_inside_the_services_configuration_is_refused() {
    let root = scratch("refused-twice");
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let dest = root.join("twice.tar.gz");
    let entry = "stack/config/sonarr/config.xml";
    let _ = forge(&dest, |builder| {
        regular(builder, "stack/compose.yaml", b"services: {restored: {}}");
        regular(builder, entry, b"<Second/>");
    });
    let (ready, ran) = watched();
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

    let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

    assert!(unpacked.is_err_and(|fault| fault.refused.as_deref() == Some(entry)));
    assert!(!ran.load(Ordering::SeqCst));
    assert_eq!(held(&paths), as_installed());
}

#[tokio::test]
async fn an_archive_holding_no_file_is_refused_and_what_it_names_is_kept() {
    let root = scratch("refused-empty");
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let dest = root.join("empty.tar.gz");
    let _ = forge(&dest, |builder| {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Directory);
        header.set_size(0);
        header.set_mode(0o700);
        header.set_cksum();
        let _ = builder.append_data(&mut header, "services/sonarr", std::io::empty());
    });
    let (ready, ran) = watched();

    let unpacked = Tar
        .extract_when(&dest, &of_sonarr(&paths), unmetered(), ready)
        .await;

    assert!(unpacked.is_err_and(|fault| !fault.writing && fault.message.contains("no file")));
    assert!(!ran.load(Ordering::SeqCst));
    assert_eq!(held(&paths), as_installed());
}

#[tokio::test]
async fn a_commit_that_fails_once_it_moved_something_says_so() {
    let root = scratch("refused-committed");
    let paths = install(&root);
    let dest = root.join("whole.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
        regular(builder, "config/baseline.json", b"archived");
    });
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let blocking = paths.config_dir().join("baseline.json.replaced");
    let ready: Ready = Box::new(move || {
        write_file(&blocking.join("inside"), "in the way");
        Ok(())
    });
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

    let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

    assert!(unpacked.is_err_and(|fault: Fault| fault.committed));
    let restored = fs::read_to_string(paths.service_config().join("sonarr/config.xml"));
    assert_eq!(restored.ok().as_deref(), Some("<Restored/>"));
}
