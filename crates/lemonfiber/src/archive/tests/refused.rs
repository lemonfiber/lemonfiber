//! What an unpacking refuses before it moves anything over what it restores, and what it
//! says of a refusal once it had.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use lemonfiber_core::archive::{Fault, Reader, Ready};
use lemonfiber_core::backup::{self, Scope};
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
        paths,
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
    let targets = backup::restored_areas(&paths, &Scope::WholeStack);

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

#[tokio::test]
async fn a_commit_that_fails_before_it_moves_anything_says_nothing_was_moved() {
    let root = scratch("refused-uncommitted");
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let dest = root.join("whole.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
        regular(builder, "stack/compose.yaml", b"services: {restored: {}}");
    });
    assert!(fs::remove_dir_all(paths.service_config()).is_ok());
    write_file(&paths.service_config(), "not a directory");
    let targets = backup::restored_areas(&paths, &Scope::WholeStack);

    let unpacked = Tar
        .extract_when(&dest, &targets, unmetered(), Box::new(|| Ok(())))
        .await;

    let Err(fault) = unpacked else {
        unreachable!("an area that is not a directory is not committed over")
    };
    assert!(!fault.committed);
    let [_, stack, baseline] = held(&paths);
    assert_eq!(stack.as_deref(), Some("services: {}"));
    assert_eq!(baseline.as_deref(), Some("current"));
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
    assert!(fs::remove_dir_all(paths.config_dir()).is_ok());
    write_file(paths.config_dir(), "not a directory");
    let targets = backup::restored_areas(&paths, &Scope::WholeStack);

    let unpacked = Tar
        .extract_when(&dest, &targets, unmetered(), Box::new(|| Ok(())))
        .await;

    assert!(unpacked.is_err_and(|fault: Fault| fault.committed));
    let restored = fs::read_to_string(paths.service_config().join("sonarr/config.xml"));
    assert_eq!(restored.ok().as_deref(), Some("<Restored/>"));
}
