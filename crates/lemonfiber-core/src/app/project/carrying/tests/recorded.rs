//! Volumes read off the record, and those nobody points to.

use lemonfiber_fixtures::ports::Stopped;

use super::*;
use crate::instant::DAY;

#[tokio::test]
async fn a_library_a_container_lost_sight_of_is_carried_where_its_new_volume_is_empty() {
    let machine = created_since("lost-sight", &[]).await;

    let over = machine.carries(&["books"], &[]).await;

    let from: Vec<&str> = over.carried.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(from, [library().as_str()], "{over:?}");
    assert!(over.outside.is_empty());
}

#[tokio::test]
async fn of_two_volumes_with_files_the_one_in_use_is_carried_and_the_other_named_once() {
    let machine = created_since("two", &[("new.epub", "a new book")]).await;

    let over = machine.carries(&["books"], &[]).await;

    let from: Vec<&str> = over.carried.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(from, [later().as_str()], "{over:?}");
    let left: Vec<&str> = over.outside.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(left, [library().as_str()]);
    assert!(machine.carries(&["books"], &[]).await.is_empty());
}

#[tokio::test]
async fn a_container_keeps_a_volume_no_directory_is_declared_for() {
    let machine = running("keeping");
    let services = ["books", "tv"].map(str::to_owned);
    let bare = |_: &str| Vec::new();
    let mounts = |service: &str| mounted(&machine.ctx, service);

    assert_eq!(keeping(&machine.ctx, &services, &bare).await, ["books"]);
    assert!(keeping(&machine.ctx, &services, &mounts).await.is_empty());

    let mut untold = running("keeping-untold");
    untold.ctx.seams.engine_volumes = Volumed::silent();
    assert_eq!(
        keeping(&untold.ctx, &services, &bare).await,
        ["books", "tv"]
    );
}

#[tokio::test]
async fn a_volume_nobody_has_is_told_of_only_where_a_directory_for_it_is_empty() {
    let machine = running("adrift");
    let orphan = Volumed::given(4);
    machine.volumes.replaced("gone", "/library", &orphan);
    machine.volumes.wrote(&orphan, "a.epub", "a book");
    machine.volumes.replaced("gone", "/library", &later());

    let found = adrift(&machine.ctx, &[machine.library()]).await;

    let named: Vec<(&str, usize)> = found
        .iter()
        .map(|one| (one.volume.as_str(), one.files))
        .collect();
    assert_eq!(named, [(orphan.as_str(), 1)], "{found:?}");
    assert!(adrift(&machine.ctx, &[]).await.is_empty());
}

#[tokio::test]
async fn a_volume_on_record_is_not_told_of_as_nobodys() {
    let machine = created_since("adrift-recorded", &[]).await;

    assert!(adrift(&machine.ctx, &[machine.library()]).await.is_empty());
}

#[tokio::test]
async fn a_volume_on_record_that_is_gone_is_said_and_forgotten() {
    let machine = running("lost");
    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
    machine.standing.lost("books");
    machine.volumes.lost(&library());

    let over = machine.carries(&[], &["books"]).await;

    let lost: Vec<&str> = over.lost.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(lost, [library().as_str()]);
    assert!(over.uncarried.is_empty());
    assert_eq!(machine.on_record(), None);
    assert!(machine.carries(&[], &["books"]).await.is_empty());
}

#[tokio::test]
async fn an_entry_of_the_record_that_names_no_volume_or_no_path_is_not_read() {
    let machine = running("planted");
    let at = crate::app::targets::beside_env(&machine.ctx, "nameless-volumes.json");
    let entry = |volume: &str, at: &str| {
        format!(r#"{{"service":"books","at":"{at}","volume":"{volume}","since":1}}"#)
    };
    let planted = format!(
        "[{},{}]",
        entry("../../etc", "/library"),
        entry(&library(), "/../library")
    );
    assert!(at.is_some_and(|at| std::fs::write(at, planted).is_ok()));

    assert_eq!(
        Recorded::read(&machine.ctx).unwrap_or_default(),
        Recorded::default()
    );
}

#[tokio::test]
async fn a_record_that_cannot_be_read_refuses_the_service() {
    let machine = running("damaged");
    let at = crate::app::targets::beside_env(&machine.ctx, "nameless-volumes.json");
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

    assert!(machine.carries(&["books"], &[]).await.refuses("books"));
}

/// The copy was made, the service went on in its volume for a day, and its container went: what
/// is newer comes along, and the earlier copy is kept.
#[tokio::test]
async fn a_volume_its_service_went_on_in_is_carried_again_once_its_container_is_gone() {
    let mut machine = running("went-on");
    let _ = machine.carries(&["books"], &[]).await;
    machine.volumes.wrote(&library(), "new.epub", "a new book");
    machine.ctx.seams.clock = Stopped::at(machine.ctx.stamp().later(DAY).seconds());
    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
    machine.standing.lost("books");

    let over = machine.carries(&[], &["books"]).await;

    assert_eq!(over.carried.len(), 1, "{over:?}");
    let new = std::fs::read_to_string(machine.library().join("new.epub"));
    assert_eq!(
        new.ok().as_deref(),
        Some("a new book"),
        "what the service reads now"
    );
    let aside = over.carried.iter().filter_map(|one| one.aside.as_ref());
    let aside: Vec<PathBuf> = aside.map(PathBuf::from).collect();
    assert!(
        matches!(aside.as_slice(), [at] if at.join("Author/a.epub").exists()),
        "{aside:?}"
    );
    assert_eq!(machine.on_record(), None);
}

/// The service went on in the directory, so that is the newer one: nothing is put over it, the
/// volume is named, and it stays on record.
#[tokio::test]
async fn a_directory_its_service_went_on_in_is_not_replaced_by_its_volume() {
    let machine = running("went-on-there");
    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
    let record = crate::app::targets::beside_env(&machine.ctx, "nameless-volumes.json");
    let record = record.unwrap_or_default();
    let before = std::fs::read_to_string(&record).unwrap_or_default();
    let _ = machine.carries(&["books"], &[]).await;
    assert!(std::fs::write(&record, before).is_ok());
    assert!(std::fs::write(machine.library().join("new.epub"), "a new book").is_ok());
    machine.standing.lost("books");

    let over = machine.carries(&[], &["books"]).await;

    assert!(over.carried.is_empty(), "{over:?}");
    let named: Vec<&str> = over.outside.iter().map(|one| one.volume.as_str()).collect();
    assert_eq!(named, [library().as_str()]);
    let new = std::fs::read_to_string(machine.library().join("new.epub"));
    assert_eq!(new.ok().as_deref(), Some("a new book"));
    assert_eq!(machine.on_record(), Some(library()));
}

/// Only its service is let into the directory: the engine says what it holds.
#[cfg(unix)]
#[tokio::test]
async fn a_directory_only_its_service_may_read_is_asked_of_the_engine() {
    use std::os::unix::fs::PermissionsExt as _;

    let machine = running("shut");
    let _ = machine.carries(&["books"], &[]).await;
    let shut = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(machine.library(), mode).is_ok()
    };
    assert!(shut(0o300));

    let over = machine.carries(&["books"], &[]).await;

    assert!(over.is_empty(), "{over:?}");
    assert!(shut(0o700));
    assert!(machine.library().join("Author/a.epub").exists());
}

/// Its container is gone and its version mounts nothing where its files were: it is left out,
/// which status and the doctor go on saying, and is not started on an empty volume.
#[tokio::test]
async fn a_service_whose_files_only_the_record_leads_to_is_left_out_and_named() {
    let machine = running("unplaced");
    machine.volumes.had("books", &later(), "/covers");
    machine.volumes.wrote(&later(), "a.jpg", "a cover");
    let _ = machine.carries(&["books"], &[]).await;
    machine.standing.lost("books");
    machine
        .volumes
        .replaced("books", "/covers", &Volumed::given(5));
    machine
        .volumes
        .replaced("books", "/covers", &Volumed::given(6));

    let scope = ["books", "tv"].map(str::to_owned);
    let started = crate::app::project::renewed(&machine.ctx, &scope, &[], |gone| gone).await;

    assert!(started.is_ok(), "{started:?}");
    let absent = machine.ctx.carrying.absent();
    assert!(
        absent.contains("books") && !absent.contains("tv"),
        "{absent:?}"
    );
    let left = crate::app::project::left_out::standing(&machine.ctx, &[]).await;
    let left: Vec<String> = left.into_iter().flatten().map(|one| one.said()).collect();
    assert!(
        matches!(left.as_slice(), [one] if one.contains("books is not started")
            && one.contains(&later())),
        "{left:?}"
    );
    let unseen = crate::app::project::unseen(&machine.ctx).await;
    let unseen: Vec<(String, String)> = unseen
        .into_iter()
        .flatten()
        .map(|one| (one.service, one.volume))
        .collect();
    assert_eq!(unseen, [("books".to_owned(), later())]);
}

/// A file stands where the directory goes, which is no place for a copy and is not replaced.
#[tokio::test]
async fn a_file_in_the_place_of_the_directory_is_refused_and_stays() {
    let machine = running("a-file-there");
    let at = machine.library();
    let _ = std::fs::remove_dir_all(&at);
    assert!(
        at.parent()
            .is_none_or(|above| std::fs::create_dir_all(above).is_ok())
    );
    assert!(std::fs::write(&at, "theirs").is_ok());

    let over = machine.carries(&["books"], &[]).await;

    assert!(over.refuses("books"), "{over:?}");
    let there = std::fs::read_to_string(&at);
    assert_eq!(there.ok().as_deref(), Some("theirs"));
}
