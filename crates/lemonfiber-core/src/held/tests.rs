use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::scratch::Scratch;

use super::entries::Tree;
use super::switching::Place;
use super::{Directory, Opening, Refused, Service, deleted, keep, measured, stage, switched};
use crate::copying::Meter;
use crate::ports::docker::Owner;

/// The moment everything here is set aside at.
const TIME: u64 = 9;

/// A meter nobody reads.
struct Unread;

impl Meter for Unread {
    fn whole(&self, _bytes: u64) {}
    fn writing(&self, _entry: &str) {}
    fn wrote(&self, _bytes: u64) {}
}

/// `text` in the file at `path`, with each directory above it.
fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

/// What the file at `path` holds, where it is there.
fn text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// The names in the directory at `path`, in order.
fn names(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A service with a configuration directory and a mount tree beneath `root`, whether or not
/// either is there.
fn sonarr(root: &Path) -> Service {
    let directory = |at: &str, kept_as: &str| Directory {
        place: Place::new(root.join(at)),
        tree: Tree {
            kept_as: PathBuf::from(kept_as),
            left_out: vec![PathBuf::from("logs")],
        },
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

/// The archive a copy of `service` as it stands is kept in.
async fn copy(engine: &Handing, service: &Service) -> Opening {
    let standing = service.standing();
    let Ok(found) = measured(engine, &standing).await else {
        unreachable!("the engine hands it over")
    };
    let spool = Scratch::new("spool");
    let into = tar::Builder::new(Vec::new());
    let kept = keep(
        engine,
        &standing,
        Arc::new(found),
        spool.path().to_path_buf(),
        into,
        Arc::new(Unread),
    )
    .await;
    opening(
        kept.ok()
            .and_then(|kept| kept.into_inner().ok())
            .unwrap_or_default(),
    )
}

/// `archive`, opened from its beginning each time.
fn opening(archive: Vec<u8>) -> Opening {
    Arc::new(move || Ok(Box::new(std::io::Cursor::new(archive.clone())) as Box<dyn Read>))
}

#[tokio::test]
async fn a_service_comes_back_as_it_was_and_nothing_else_is_left() {
    let (scratch, engine, service) = laid_out("comes-back");
    let archive = copy(&engine, &service).await;
    let config = scratch.path().join("config/sonarr");
    write(&config.join("db"), "changed since");
    engine.give(&config.join("db"), (7, 7, 0o666));
    write(&config.join("new"), "made since");

    let staged = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;
    let Ok(staged) = staged else {
        unreachable!("the copy was not staged: {staged:?}")
    };
    assert_eq!(text(&config.join("db")).as_deref(), Some("changed since"));
    let raised: Vec<&Path> = staged
        .kept
        .entries
        .iter()
        .filter(|entry| entry.is_raised())
        .map(|entry| entry.name.as_path())
        .collect();
    assert_eq!(raised, [Path::new("services/sonarr/helper")]);

    let let_go = switched(engine.as_ref(), &[staged])
        .await
        .ok()
        .and_then(|done| done.settle(TIME).ok());
    let standing = deleted(engine.as_ref(), &service.owner, let_go.unwrap_or_default()).await;

    assert_eq!(standing, Vec::<PathBuf>::new());
    assert_eq!(names(&config), ["db", "helper"]);
    assert_eq!(text(&config.join("db")).as_deref(), Some("rows"));
    assert_eq!(engine.owner(&config), (1000, 1000, 0o750));
    assert_eq!(engine.owner(&config.join("db")), (1000, 1000, 0o600));
    assert_eq!(engine.owner(&config.join("helper")), (0, 0, 0o755));
    assert_eq!(names(&scratch.path().join("config")), ["sonarr"]);
    assert_eq!(names(&scratch.path().join("mounts")), ["sonarr"]);
}

#[tokio::test]
async fn a_copy_that_comes_back_as_somebody_elses_replaces_nothing() {
    let (scratch, engine, service) = laid_out("somebody-elses");
    let archive = copy(&engine, &service).await;
    let config = scratch.path().join("config/sonarr");
    write(&config.join("db"), "changed since");
    let mapping = Handing::mapping_all_to(100_000);

    let refused = stage(mapping.as_ref(), &service, &archive, TIME, Arc::new(Unread))
        .await
        .err();

    assert_eq!(
        refused.map(|refused| refused.to_string()).as_deref(),
        Some(
            "services/sonarr came back as a directory of 100000:1000 with mode 0750, and was \
             a directory of 1000:1000 with mode 0750 in the copy"
        )
    );
    assert_eq!(text(&config.join("db")).as_deref(), Some("changed since"));
    assert_eq!(names(&scratch.path().join("config")), ["sonarr"]);
    assert_eq!(names(&scratch.path().join("mounts")), ["sonarr"]);
}

#[tokio::test]
async fn an_engine_that_stops_part_of_the_way_replaces_nothing() {
    let (scratch, engine, service) = laid_out("stops");
    let archive = copy(&engine, &service).await;
    for answered in [0, 1] {
        engine.stopping_after(answered);

        let refused = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;

        assert!(matches!(refused, Err(Refused::Unmoved(_))), "{refused:?}");
        assert_eq!(
            names(&scratch.path().join("config")),
            ["sonarr"],
            "{answered}"
        );
        let database = scratch.path().join("config/sonarr/db");
        assert_eq!(text(&database).as_deref(), Some("rows"));
    }
    engine.stopping_after(0);
    assert!(measured(engine.as_ref(), &service).await.is_err());
}

#[tokio::test]
async fn a_directory_that_is_gone_is_made_and_one_the_copy_holds_nothing_of_is_left() {
    let (scratch, engine, service) = laid_out("gone-and-left");
    assert!(std::fs::remove_dir_all(scratch.path().join("mounts")).is_ok());
    let archive = copy(&engine, &service).await;
    write(&scratch.path().join("mounts/sonarr/site"), "made since");
    let config = scratch.path().join("config");
    assert!(std::fs::remove_dir_all(config.join("sonarr")).is_ok());

    let Ok(staged) = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await
    else {
        unreachable!("the copy goes where nothing is")
    };
    assert_eq!(staged.service.directories.len(), 1);
    let Ok(done) = switched(engine.as_ref(), &[staged]).await else {
        unreachable!("nothing is in the way")
    };
    assert_eq!(names(&config.join("sonarr")), ["db", "helper"]);
    assert_eq!(done.back(), Vec::new());

    assert!(!config.join("sonarr").exists());
    let site = scratch.path().join("mounts/sonarr/site");
    assert_eq!(text(&site).as_deref(), Some("made since"));
}

#[tokio::test]
async fn what_a_cut_off_act_left_is_put_right_before_the_next_and_named() {
    let (scratch, engine, service) = laid_out("cut-off-before");
    let archive = copy(&engine, &service).await;
    let config = scratch.path().join("config");
    write(&config.join("sonarr.replaced/db"), "older");
    write(&config.join("sonarr.restoring/db"), "half");

    let staged = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;

    let left = staged.ok().map(|staged| (staged.earlier, staged.discarded));
    assert_eq!(
        left,
        Some((
            vec![config.join("sonarr.kept-9")],
            vec![config.join("sonarr.discarded-9")]
        ))
    );
}

#[tokio::test]
async fn an_archive_that_is_not_ours_never_reaches_the_engine() {
    let (scratch, engine, service) = laid_out("not-ours");
    let mut hostile = tar::Builder::new(Vec::new());
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_size(0);
    assert!(
        hostile
            .append_link(&mut link, "services/sonarr/db", "/etc/passwd")
            .is_ok()
    );
    let unread: Opening = Arc::new(|| Err(std::io::Error::other("the disk is gone")));

    for (archive, said) in [
        (opening(hostile.into_inner().unwrap_or_default()), "Symlink"),
        (unread, "the disk is gone"),
    ] {
        let refused = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread))
            .await
            .err();
        assert!(refused.is_some_and(|refused| refused.to_string().contains(said)));
    }
    assert_eq!(engine.asked(), Vec::new());
    assert_eq!(names(&scratch.path().join("config")), ["sonarr"]);
}

#[tokio::test]
async fn a_place_nothing_can_be_staged_beside_is_refused_naming_it() {
    let (scratch, engine, service) = laid_out("nowhere-to-stage");
    let archive = copy(&engine, &service).await;
    assert!(std::fs::remove_dir_all(scratch.path().join("mounts")).is_ok());
    write(&scratch.path().join("mounts"), "a file");

    let refused = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;

    assert!(
        matches!(&refused, Err(Refused::Here { at, .. }) if at.starts_with(scratch.path())),
        "{refused:?}"
    );
    assert_eq!(names(&scratch.path().join("config")), ["sonarr"]);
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

/// A service can put a link where a switch had a directory, and the engine would empty what it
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

/// What a switch left at the top of a service's directory is in no copy of it, so a copy made
/// with it there goes back.
#[tokio::test]
async fn what_a_switch_left_in_a_directory_is_in_no_copy_of_it_and_named() {
    let (scratch, engine, service) = laid_out("left-out");
    let config = scratch.path().join("config/sonarr");
    write(&config.join(".kept-7/db"), "older");
    write(&config.join("deep/.kept-7/db"), "theirs");
    let archive = copy(&engine, &service).await;
    let found = measured(engine.as_ref(), &service.standing()).await;
    let named = found.map(|found| found.taken.apart).unwrap_or_default();
    assert_eq!(named, [PathBuf::from("services/sonarr/.kept-7")]);

    let staged = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;

    assert!(staged.is_ok(), "{staged:?}");
    let staged = scratch.path().join("config/sonarr.restoring");
    assert_eq!(names(&staged), ["db", "deep", "helper"]);
    assert_eq!(names(&staged.join("deep")), [".kept-7"]);
}

#[tokio::test]
async fn one_file_of_a_staged_copy_is_read_and_replaced_and_keeps_its_owner() {
    let (scratch, engine, service) = laid_out("one-file");
    let archive = copy(&engine, &service).await;
    let Ok(staged) = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await
    else {
        unreachable!("the engine unpacks it")
    };
    let database = Path::new("services/sonarr/db");

    let before = staged.read(engine.as_ref(), database).await;
    let wrote = staged.write(engine.as_ref(), database, b"rows and more".to_vec());
    assert!(wrote.await.is_ok());

    assert_eq!(before.ok(), Some(b"rows".to_vec()));
    let there = scratch.path().join("config/sonarr.restoring/db");
    assert_eq!(text(&there).as_deref(), Some("rows and more"));
    assert_eq!(engine.owner(&there), (1000, 1000, 0o600));
    let untouched = scratch.path().join("config/sonarr/db");
    assert_eq!(text(&untouched).as_deref(), Some("rows"));

    for name in ["services/sonarr/none", "services/sonarr"] {
        let read = staged.read(engine.as_ref(), Path::new(name)).await;
        assert!(matches!(read, Err(Refused::Here { .. })), "{name}");
        let wrote = staged.write(engine.as_ref(), Path::new(name), Vec::new());
        assert!(matches!(wrote.await, Err(Refused::Here { .. })), "{name}");
    }
    engine.stopping_after(0);
    let read = staged.read(engine.as_ref(), database).await;
    assert!(matches!(read, Err(Refused::Unmoved(_))));
    let wrote = staged.write(engine.as_ref(), database, Vec::new());
    assert!(matches!(wrote.await, Err(Refused::Unmoved(_))));
}

/// The engine is not asked for a service with no directory, and one that says it handed a
/// service over and did not is not believed.
#[tokio::test]
async fn an_engine_that_hands_nothing_over_is_not_taken_for_an_empty_service() {
    let (_scratch, engine, service) = laid_out("handed-nothing");
    let none = Service {
        directories: Vec::new(),
        ..service.clone()
    };
    let nothing = measured(engine.as_ref(), &none).await;
    assert!(nothing.is_ok_and(|found| found.taken.entries.is_empty()));
    assert_eq!(engine.asked(), Vec::new());

    let refused = measured(Handing::silent().as_ref(), &service).await.err();
    let said = refused.map(|why| why.to_string()).unwrap_or_default();
    assert!(said.contains("without handing anything over"), "{said}");

    assert!(
        std::fs::remove_dir_all(
            service
                .directories
                .first()
                .map_or(Path::new(""), |one| one.place.at())
        )
        .is_ok()
    );
    assert!(measured(engine.as_ref(), &service).await.is_err());
}

/// A place whose copy has nowhere to be made is refused, naming it.
#[cfg(unix)]
#[tokio::test]
async fn a_place_whose_directory_cannot_be_made_is_refused_naming_it() {
    use std::os::unix::fs::PermissionsExt as _;

    let (scratch, engine, service) = laid_out("shut-to-stage");
    let archive = copy(&engine, &service).await;
    assert!(std::fs::remove_dir_all(scratch.path().join("mounts")).is_ok());
    let mode = |mode| {
        std::fs::set_permissions(scratch.path(), std::fs::Permissions::from_mode(mode)).is_ok()
    };
    assert!(mode(0o500));

    let refused = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;

    assert!(mode(0o700));
    let mounts = scratch.path().join("mounts");
    assert!(
        matches!(&refused, Err(Refused::Here { at, .. }) if at.starts_with(&mounts)),
        "{refused:?}"
    );
}

/// A container that writes a mount point could move a name of its own between a look at it and its
/// use, so nothing is staged or switched there before it is stopped.
#[tokio::test]
async fn nothing_is_staged_or_switched_in_a_mount_point_while_its_service_runs() {
    let (scratch, engine, service) = laid_out("mounted-running");
    let archive = copy(&engine, &service).await;
    let record = scratch.path().join("switching.json");
    let mut service = service;
    for directory in &mut service.directories {
        let at = directory.place.at().to_path_buf();
        directory.place = Place::mounted(at, Some(record.clone()));
    }
    let running = vec![crate::ports::docker::Writing {
        name: "lemonfiber-sonarr-1".to_owned(),
        project: "lemonfiber".to_owned(),
        service: "sonarr".to_owned(),
        sources: Vec::new(),
    }];
    let config = scratch.path().join("config/sonarr");
    let before = names(&config);

    engine.run(running.clone());
    let refused = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;
    assert!(
        matches!(&refused, Err(Refused::Written { by, .. }) if by == "lemonfiber-sonarr-1"),
        "{refused:?}"
    );
    assert_eq!(names(&config), before);

    engine.run(Vec::new());
    let staged = stage(engine.as_ref(), &service, &archive, TIME, Arc::new(Unread)).await;
    let Ok(staged) = staged else {
        unreachable!("nothing runs: {staged:?}")
    };
    engine.run(running);
    let held = switched(engine.as_ref(), std::slice::from_ref(&staged)).await;
    let Err(held) = held else {
        unreachable!("its service runs again")
    };
    assert!(held.why.to_string().contains("lemonfiber-sonarr-1"));
    assert!(held.astray.is_empty() && !record.exists());

    engine.run(Vec::new());
    assert!(switched(engine.as_ref(), &[staged]).await.is_ok());
    assert!(record.exists());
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
