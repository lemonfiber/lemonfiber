//! Volumes read off the record, and those nobody points to.

use super::*;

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
