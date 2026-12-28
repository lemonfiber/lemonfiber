//! What a restore of one service unpacks: entries under that service alone.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use lemonfiber_core::archive::{Fault, Reader, Ready};
use lemonfiber_core::backup::{self, Grounds, Scope};

use super::{forge, install, regular, scratch, unmetered, write_file};
use crate::archive::Tar;

#[tokio::test]
async fn an_archive_of_one_service_carrying_anything_else_is_refused_with_nothing_written() {
    for (name, stray) in [
        ("scoped-sibling", "services/radarr/config.xml"),
        ("scoped-baseline", "config/baseline.json"),
        ("scoped-stack", "stack/compose.yaml"),
        ("scoped-prefix", "services/sonarr-other/config.xml"),
        ("scoped-mounted", "stack/config/sonarr/config.xml"),
    ] {
        let root = scratch(name);
        let paths = install(&root);
        write_file(
            &paths.service_config().join("radarr/config.xml"),
            "<Radarr/>",
        );
        write_file(&paths.config_dir().join("baseline.json"), "{}");
        let dest = root.join("forged.tar.gz");
        let _ = forge(&dest, |builder| {
            regular(builder, "services/sonarr/config.xml", b"<Restored/>");
            regular(builder, stray, b"<Stray/>");
        });
        let targets = backup::restored_areas(
            &Grounds::carried(&paths),
            &Scope::Service {
                name: "sonarr".to_owned(),
            },
        );

        let ran = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&ran);
        let ready: Ready = Box::new(move |_| {
            seen.store(true, Ordering::SeqCst);
            Ok(())
        });

        let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

        let Err(fault) = unpacked else {
            unreachable!("{name}: a stray entry is not unpacked")
        };
        assert_eq!(fault.refused.as_deref(), Some(stray), "{name}");
        assert!(fault.message.contains("outside every area"), "{name}");
        assert!(!fault.committed, "{name}");
        assert!(
            !ran.load(Ordering::SeqCst),
            "{name}: nothing ran before the refusal"
        );
        let read = |path: std::path::PathBuf| fs::read_to_string(path).ok();
        assert_eq!(
            read(paths.service_config().join("sonarr/config.xml")).as_deref(),
            Some("<Config/>"),
            "{name}"
        );
        assert_eq!(
            read(paths.service_config().join("radarr/config.xml")).as_deref(),
            Some("<Radarr/>"),
            "{name}"
        );
        assert_eq!(
            read(paths.config_dir().join("baseline.json")).as_deref(),
            Some("{}"),
            "{name}"
        );
        assert_eq!(
            read(paths.stack().join("compose.yaml")).as_deref(),
            Some("services: {}"),
            "{name}"
        );
        assert!(
            !paths.service_config().join("sonarr-other").exists(),
            "{name}"
        );
    }
}

#[tokio::test]
async fn an_archive_staged_whole_is_not_committed_where_what_runs_before_it_fails() {
    let root = scratch("scoped-unready");
    let paths = install(&root);
    let dest = root.join("staged.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
    });
    let targets = backup::restored_areas(
        &Grounds::carried(&paths),
        &Scope::Service {
            name: "sonarr".to_owned(),
        },
    );
    let ran = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&ran);
    let ready: Ready = Box::new(move |_| {
        seen.store(true, Ordering::SeqCst);
        Err(Fault::new("not ready"))
    });

    let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

    assert!(unpacked.is_err_and(|fault| fault.message == "not ready"));
    assert!(ran.load(Ordering::SeqCst));
    let kept = fs::read_to_string(paths.service_config().join("sonarr/config.xml"));
    assert_eq!(kept.ok().as_deref(), Some("<Config/>"));
    let staged = fs::read_dir(paths.service_config());
    let left: Vec<String> = staged
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!left.is_empty());
    assert!(
        left.iter()
            .all(|one| !one.ends_with(crate::archive::STAGING)),
        "{left:?}"
    );
}

#[tokio::test]
async fn what_runs_first_is_told_where_each_copy_is_staged_and_what_it_changes_there_lands() {
    let root = scratch("scoped-staged");
    let paths = install(&root);
    let dest = root.join("whole.tar.gz");
    let _ = forge(&dest, |builder| {
        regular(builder, "config/keys.json", b"the backup's");
    });
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);
    let config = paths.config_dir().to_path_buf();
    let ready: Ready = Box::new(move |staged| {
        let copy = staged
            .iter()
            .find(|(target, _)| *target == config)
            .map(|(_, copy)| copy.join("keys.json"))
            .ok_or_else(|| Fault::new("the configuration was not staged"))?;
        let held = fs::read_to_string(&copy).unwrap_or_default();
        fs::write(&copy, held.replace("the backup's", "corrected"))
            .map_err(|_| Fault::new("the copy was not written"))
    });

    let unpacked = Tar.extract_when(&dest, &targets, unmetered(), ready).await;

    assert!(unpacked.is_ok(), "{unpacked:?}");
    assert_eq!(
        fs::read_to_string(paths.config_dir().join("keys.json")).ok(),
        Some("corrected".to_owned())
    );
}
