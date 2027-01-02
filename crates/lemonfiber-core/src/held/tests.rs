use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::scratch::Scratch;

use super::{Directory, Service, deleted, measured};
use crate::ports::docker::Owner;

/// `text` in the file at `path`, with each directory above it.
fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

/// What the file at `path` holds, where it is there.
fn text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// A service with a configuration directory and a mount tree beneath `root`, whether or not
/// either is there.
fn sonarr(root: &Path) -> Service {
    let directory = |at: &str, kept_as: &str| Directory {
        at: root.join(at),
        kept_as: PathBuf::from(kept_as),
    };
    Service {
        owner: Owner {
            project: "lemonfiber".to_owned(),
            service: "sonarr".to_owned(),
        },
        directories: vec![
            directory("config/sonarr", "services/sonarr"),
            directory("mounts/sonarr", "stack/mounts/sonarr"),
        ],
    }
}

/// That service laid out on disk with files of two users, and the engine that knows whose.
fn laid_out(name: &str) -> (Scratch, Arc<Handing>, Service) {
    let scratch = Scratch::new(name);
    let engine = Handing::willing();
    let config = scratch.path().join("config/sonarr");
    write(&config.join("db"), "rows");
    write(&config.join("logs/today"), "noise");
    write(&config.join("helper"), "runs");
    write(&scratch.path().join("mounts/sonarr/site"), "page");
    engine.give(&config, (1000, 1000, 0o750));
    engine.give(&config.join("db"), (1000, 1000, 0o600));
    engine.give(&config.join("helper"), (0, 0, 0o4755));
    let service = sonarr(scratch.path());
    (scratch, engine, service)
}

#[cfg(unix)]
#[tokio::test]
async fn what_the_operator_may_not_empty_is_handed_over_first_and_answered_where_it_stays() {
    use std::os::unix::fs::PermissionsExt as _;

    let (scratch, engine, service) = laid_out("handed-over");
    let theirs = |name: &str| {
        let path = scratch.path().join(name);
        write(&path.join("inside/file"), "theirs");
        let shut = std::fs::Permissions::from_mode(0o500);
        assert!(std::fs::set_permissions(path.join("inside"), shut).is_ok());
        path
    };
    let (first, second) = (theirs("first"), theirs("second"));

    let gone = deleted(engine.as_ref(), &service.owner, vec![first.clone()]).await;
    assert_eq!(gone, Vec::<PathBuf>::new());
    assert!(!first.exists());

    engine.stopping_after(0);
    let stays = deleted(engine.as_ref(), &service.owner, vec![second.clone()]).await;
    assert_eq!(stays.is_empty(), !second.exists());
    let open = std::fs::Permissions::from_mode(0o700);
    let _ = std::fs::set_permissions(second.join("inside"), open);
}

/// A service can put a link where a copy stood, and the engine would empty what it
/// leads to: it is never asked for one.
#[cfg(unix)]
#[tokio::test]
async fn what_a_link_leads_to_is_never_emptied() {
    use std::os::unix::fs::PermissionsExt as _;

    let (scratch, engine, service) = laid_out("a-link-stands");
    let elsewhere = scratch.path().join("elsewhere");
    write(&elsewhere.join("file"), "theirs");
    let shut = scratch.path().join("shut");
    assert!(std::fs::create_dir(&shut).is_ok());
    let link = shut.join(".discarded-7");
    assert!(std::os::unix::fs::symlink(&elsewhere, &link).is_ok());
    let mode = std::fs::Permissions::from_mode;
    assert!(std::fs::set_permissions(&shut, mode(0o500)).is_ok());

    let stays = deleted(engine.as_ref(), &service.owner, vec![link.clone()]).await;

    assert_eq!(engine.asked(), Vec::new());
    assert_eq!(stays.is_empty(), link.symlink_metadata().is_err());
    assert_eq!(text(&elsewhere.join("file")).as_deref(), Some("theirs"));
    let _ = std::fs::set_permissions(&shut, mode(0o700));
}

/// An engine that says it handed a service over and did not is not believed.
#[tokio::test]
async fn an_engine_that_hands_nothing_over_is_not_taken_for_an_empty_service() {
    let (scratch, engine, service) = laid_out("handed-nothing");

    let refused = measured(Handing::silent().as_ref(), &service).await.err();
    let said = refused.map(|why| why.to_string()).unwrap_or_default();
    assert!(said.contains("without handing anything over"), "{said}");

    assert!(std::fs::remove_dir_all(scratch.path().join("config/sonarr")).is_ok());
    assert!(measured(engine.as_ref(), &service).await.is_err());
}

/// What lies in a mount point is handed to the engine only once nothing may write there. The
/// shared memory of a Linux machine is a mount point any user may write.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn what_lies_in_a_mount_point_something_writes_is_not_handed_over() {
    use std::os::unix::fs::PermissionsExt as _;

    let (_scratch, engine, service) = laid_out("mounted-discarded");
    let shared = Path::new("/dev/shm");
    let at = shared.join(format!("lemonfiber-discarded-{}", std::process::id()));
    write(&at.join("inside/file"), "theirs");
    let mode = |mode| {
        let set = std::fs::Permissions::from_mode(mode);
        let _ = std::fs::set_permissions(at.join("inside"), set);
    };
    mode(0o500);
    engine.run(vec![crate::ports::docker::Writing {
        name: "files".to_owned(),
        sources: vec![shared.to_path_buf()],
        ..Default::default()
    }]);

    let stays = deleted(engine.as_ref(), &service.owner, vec![at.clone()]).await;

    assert_eq!(engine.asked(), Vec::new());
    assert_eq!(stays.is_empty(), !at.exists());
    engine.run(Vec::new());
    let _ = deleted(engine.as_ref(), &service.owner, vec![at.clone()]).await;
    assert!(!at.exists());
}
