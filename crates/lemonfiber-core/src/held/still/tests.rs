use std::path::{Path, PathBuf};

use lemonfiber_fixtures::handing::Handing;

use super::unheld;
use crate::held::Refused;
use crate::ports::docker::Writing;

/// A container called `name` that runs and may write `source`.
fn writing(name: &str, source: impl Into<PathBuf>) -> Writing {
    Writing {
        name: name.to_owned(),
        sources: vec![source.into()],
        ..Writing::default()
    }
}

/// A mount point nothing is at.
fn mounted() -> PathBuf {
    PathBuf::from("/lemonfiber/none/sonarr")
}

/// Who holds the mount point `at` where `running` runs, or nothing where nobody does.
async fn held(running: Vec<Writing>, at: &Path) -> Option<String> {
    let engine = Handing::willing();
    engine.run(running);
    match unheld(engine.as_ref(), at, |_| false).await {
        Ok(()) => None,
        Err(Refused::Written { by, .. }) => Some(by),
        Err(other) => unreachable!("the engine says who runs: {other}"),
    }
}

#[tokio::test]
async fn whoever_may_write_a_mount_point_holds_it_wherever_its_own_mount_begins() {
    for source in [
        "/lemonfiber/none/sonarr",
        "/lemonfiber/none",
        "/lemonfiber/none/sonarr/db",
    ] {
        let running = vec![writing("beside", "/srv/media"), writing("files", source)];
        let by = held(running, &mounted()).await;
        assert_eq!(by.as_deref(), Some("files"), "{source}");
    }
    let near = vec![writing("beside", "/lemonfiber/none/sonarr-two")];
    assert_eq!(held(near, &mounted()).await, None);
}

/// The directory the system keeps its devices in is a mount point on every Unix.
#[cfg(unix)]
#[tokio::test]
async fn only_a_mount_point_is_asked_about_and_silence_is_no_leave() {
    let engine = Handing::willing();
    engine.stopping_after(0);

    let unasked = super::unwritten(engine.as_ref(), &mounted(), |_| true).await;
    let silent = super::unwritten(engine.as_ref(), Path::new("/dev"), |_| false).await;

    assert!(unasked.is_ok());
    assert!(matches!(silent, Err(Refused::Unmoved(_))), "{silent:?}");
}

#[tokio::test]
async fn a_container_of_ones_own_holds_it_by_whatever_name_the_engine_mounts_it() {
    let engine = Handing::willing();
    engine.run(vec![writing("sonarr-1", "/another/name")]);

    let refused = unheld(engine.as_ref(), &mounted(), |one| one.name == "sonarr-1").await;

    let said = refused.err().map(|why| why.to_string()).unwrap_or_default();
    assert!(said.contains("sonarr-1"), "{said}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_mount_point_is_known_through_a_link_and_by_the_name_a_desktop_engine_gives_it() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("still-link");
    let Ok(at) = scratch.path().canonicalize().map(|at| at.join("disk")) else {
        unreachable!("the scratch directory is there")
    };
    assert!(std::fs::create_dir(&at).is_ok());
    let link = scratch.path().join("link");
    assert!(std::os::unix::fs::symlink(&at, &link).is_ok());
    let desktop = Path::new("/host_mnt").join(at.strip_prefix("/").unwrap_or(&at));

    for source in [link, desktop] {
        let by = held(vec![writing("files", source)], &at);
        assert_eq!(by.await.as_deref(), Some("files"));
    }
}
