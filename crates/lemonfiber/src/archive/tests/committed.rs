//! The order a restore of the whole stack commits its areas in, and what it leaves of
//! lemonfiber's configuration.

use std::fs::{self, File};

use lemonfiber_core::archive::Reader;
use lemonfiber_core::backup::{self, Grounds, Scope};
use lemonfiber_core::config::paths::Paths;

use super::{forge, install, regular, scratch, unmetered, write_file};
use crate::archive::Tar;

/// An install whose configuration keeps a baseline, and a whole-stack archive of it
/// carrying `baseline` as its own where one is given.
fn whole(name: &str, baseline: Option<&[u8]>) -> (lemonfiber_fixtures::scratch::Scratch, Paths) {
    let root = scratch(name);
    let paths = install(&root);
    write_file(&paths.config_dir().join("baseline.json"), "current");
    let _ = forge(&root.join("whole.tar.gz"), |builder| {
        regular(builder, "services/sonarr/config.xml", b"<Restored/>");
        regular(builder, "stack/compose.yaml", b"services: {restored: {}}");
        if let Some(baseline) = baseline {
            regular(builder, "config/baseline.json", baseline);
        }
    });
    (root, paths)
}

/// What the baseline of `paths` holds.
fn baseline(paths: &Paths) -> Option<String> {
    fs::read_to_string(paths.config_dir().join("baseline.json")).ok()
}

#[tokio::test]
async fn a_restore_of_the_whole_stack_ends_with_the_archives_baseline_where_it_carries_one() {
    for (name, carried, left) in [
        (
            "committed-carried",
            Some(b"archived".as_slice()),
            "archived",
        ),
        ("committed-uncarried", None, "forgotten"),
    ] {
        let (root, paths) = whole(name, carried);
        let forgotten = paths.config_dir().join("baseline.json");
        let ready = Box::new(move || {
            fs::write(&forgotten, "forgotten")
                .map_err(|_| lemonfiber_core::archive::Fault::new("unwritten"))
        });
        let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

        let unpacked = Tar
            .extract_when(&root.join("whole.tar.gz"), &targets, unmetered(), ready)
            .await;

        assert!(unpacked.is_ok(), "{name}");
        assert_eq!(baseline(&paths).as_deref(), Some(left), "{name}");
        let restored = fs::read_to_string(paths.service_config().join("sonarr/config.xml"));
        assert_eq!(restored.ok().as_deref(), Some("<Restored/>"), "{name}");
    }
}

#[cfg(unix)]
mod failing {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::PathBuf;

    use lemonfiber_core::archive::Reader;
    use lemonfiber_core::backup::{self, Grounds, Scope};

    use super::{baseline, unmetered, whole};
    use crate::archive::Tar;

    /// A directory made unwritable while this is held, and writable again when it is
    /// dropped, whichever way the test ends.
    struct Unwritable(PathBuf);

    impl Drop for Unwritable {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    #[tokio::test]
    async fn a_restore_of_the_whole_stack_stopped_before_the_configuration_leaves_it_as_it_was() {
        let (root, paths) = whole("committed-stopped", Some(b"archived"));
        let stack = Unwritable(paths.stack());
        let shut = paths.stack();
        let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

        let unpacked = Tar
            .extract_when(
                &root.join("whole.tar.gz"),
                &targets,
                unmetered(),
                Box::new(move || {
                    fs::set_permissions(&shut, fs::Permissions::from_mode(0o555))
                        .map_err(|_| lemonfiber_core::archive::Fault::new("left writable"))
                }),
            )
            .await;

        drop(stack);
        assert!(unpacked.is_err_and(|fault| fault.committed));
        assert_eq!(baseline(&paths).as_deref(), Some("current"));
    }
}

/// A restore replaces what each service's runs left and leaves the locks beside it alone, so
/// the one it holds meanwhile is still the one a run asks for.
#[tokio::test]
async fn a_restore_of_the_whole_stack_leaves_a_lock_that_is_held_in_force() {
    let root = scratch("committed-lock");
    let paths = install(&root);
    let left = paths.scheduled().join("recyclarr.json");
    write_file(&left, "current");
    let _ = forge(&root.join("whole.tar.gz"), |builder| {
        regular(builder, "config/scheduled/recyclarr.json", b"archived");
    });
    let lock = paths.run_locks().join("recyclarr.lock");
    write_file(&lock, "");
    let held = File::options().write(true).open(&lock);
    assert!(held.as_ref().is_ok_and(|held| held.try_lock().is_ok()));
    let targets = backup::restored_areas(&Grounds::carried(&paths), &Scope::WholeStack);

    let unpacked = Tar
        .extract(&root.join("whole.tar.gz"), &targets, unmetered())
        .await;

    assert!(unpacked.is_ok(), "{unpacked:?}");
    assert_eq!(fs::read_to_string(&left).ok().as_deref(), Some("archived"));
    let asked = File::options().write(true).open(&lock);
    assert!(asked.is_ok_and(|asked| asked.try_lock().is_err()));
}
