//! Services that go for good.

use super::*;

/// The library, on the way out of a machine that mounts nothing in its place.
async fn leaves(machine: &Machine) -> Result<CarriedOver, Uncarried> {
    let bare = |_: &str| Vec::new();
    into_their_trees(&machine.ctx, &["books".to_owned()], &bare).await
}

#[tokio::test]
async fn a_service_that_leaves_after_its_container_went_has_its_files_read_off_the_record() {
    let machine = running("left");
    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&["books".to_owned()], &[]), &bare).await;
    machine.standing.lost("books");

    let over = leaves(&machine).await.unwrap_or_default();

    assert_eq!(over.carried.len(), 1, "{over:?}");
    assert!(machine.library().join("Author/a.epub").exists());
}

#[tokio::test]
async fn a_service_does_not_leave_where_the_engine_does_not_say_what_it_has() {
    let mut machine = running("unsaid");
    machine.ctx.seams.engine_volumes = Volumed::silent();

    let refused = leaves(&machine).await.err();

    assert_eq!(refused.map(|one| one.service).as_deref(), Some("books"));
}

#[tokio::test]
async fn a_service_does_not_leave_where_no_directory_can_be_named_after_its_volume() {
    let machine = running("placeless");
    machine.volumes.had("books", &library(), "/");

    let refused = leaves(&machine).await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|one| one.why.contains("named after /")),
        "{refused:?}"
    );
    assert!(machine.standing.heard().is_empty());
}

#[tokio::test]
async fn volumes_left_are_named_for_a_container_that_is_there_and_one_that_went() {
    let machine = running("left-there");
    let books = ["books".to_owned()];
    let named = |over: CarriedOver| -> Vec<String> {
        over.left.into_iter().map(|one| one.volume).collect()
    };

    assert_eq!(named(left(&machine.ctx, &books).await), [library()]);

    let bare = |_: &str| Vec::new();
    let _ = carried_over(&machine.ctx, (&books, &[]), &bare).await;
    machine.standing.lost("books");
    assert_eq!(named(left(&machine.ctx, &books).await), [library()]);
}

#[test]
fn a_path_nothing_is_mounted_at_has_a_place_only_beneath_the_services_tree() {
    let machine = running("unmounted");

    let place = unmounted(&machine.ctx, "books", "/calibre-library");

    assert_eq!(
        place.map(|one| one.from),
        Some(machine.project.join("mounts/books/calibre-library"))
    );
    for at in ["library", "/", "/../out", "/a/../../b"] {
        assert_eq!(unmounted(&machine.ctx, "books", at), None, "{at}");
    }
}

/// The files of one were copied before those of the other were refused, which is said.
#[tokio::test]
async fn what_was_copied_before_a_refusal_is_said_with_it() {
    let machine = running("copied-before");
    machine.volumes.planted(&later(), "../../outside");
    machine.volumes.had("tv", &later(), "/cache");
    let services = ["books", "tv"].map(str::to_owned);
    let mounts = |service: &str| mounted(&machine.ctx, service);

    let refused = into_their_trees(&machine.ctx, &services, &mounts)
        .await
        .err();

    let why = refused.map(|one| one.why).unwrap_or_default();
    let copied = format!(
        "Copied before that, and left there: books's files to {}",
        machine.library().display()
    );
    assert!(why.contains(&copied), "{why}");
    assert!(machine.library().join("Author/a.epub").exists());
}
