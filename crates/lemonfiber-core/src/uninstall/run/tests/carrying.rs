//! What services keep in volumes nobody named comes along before their containers go.

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::volumed::Volumed;

use super::*;

/// A machine whose only service, stopped, keeps a file in a volume nobody named.
fn keeping() -> (Ctx, Arc<Volumed>) {
    let volumes = Volumed::holding(&[(Volumed::given(1).as_str(), &[("a.epub", "a book")])]);
    volumes.had("id-sonarr", &Volumed::given(1), "/library");
    let mut ctx = kept(running(Lifecycle::Exited, Health::None));
    let project = Scratch::of_this_test();
    ctx.settings.stack_dir = Some(project.join("data/stack"));
    ctx.settings.env_file = Some(project.join("config/.env"));
    assert!(std::fs::create_dir_all(project.join("data/stack")).is_ok());
    assert!(std::fs::create_dir_all(project.join("config")).is_ok());
    ctx = crate::test_support::Holds::holding(ctx, project);
    ctx.seams.engine_volumes = volumes.clone();
    (ctx, volumes)
}

/// The code a confirmed removal of `tier` is refused with, `leaving` the volumes or not.
async fn refused(ctx: &Ctx, tier: Tier, leaving: bool) -> Option<String> {
    let asked = Removing::surveying(tier)
        .confirmed(true)
        .leaving_volumes(leaving);
    let refused = uninstall(ctx, asked).await.err();
    refused.map(|problem| problem.code.to_string())
}

#[tokio::test]
async fn a_removal_of_the_containers_is_refused_where_files_cannot_come_along() {
    let (mut ctx, _) = keeping();
    ctx.seams.trees = Handing::unpacking_nothing();

    assert_eq!(
        refused(&ctx, Tier::Services, false).await.as_deref(),
        Some("GONE-5")
    );
}

#[tokio::test]
async fn files_that_are_to_stay_in_their_volume_are_named_and_not_copied() {
    let (mut ctx, _) = keeping();
    ctx.seams.trees = Handing::unpacking_nothing();

    let asked = Removing::surveying(Tier::Services)
        .confirmed(true)
        .leaving_volumes(true);
    let done = answer(&ctx, asked).await;

    let left: Vec<String> = done
        .iter()
        .flat_map(|one| &one.carried_over.left)
        .map(|one| one.volume.clone())
        .collect();
    assert_eq!(left, [Volumed::given(1)]);
    assert!(done.is_some_and(|one| one.carried_over.carried.is_empty()));
}

#[tokio::test]
async fn a_removal_that_takes_no_container_carries_nothing_over() {
    let (ctx, volumes) = keeping();

    assert_eq!(refused(&ctx, Tier::Stop, false).await, None);
    assert!(volumes.handed_over().is_empty());
}

/// A machine laid out beneath a directory of its own, with a book people put in a service's
/// tree, that has `eraser` take its files away; the book's directory.
fn shelving(eraser: &Arc<Erasing>) -> (Ctx, PathBuf) {
    let dir = Scratch::of_this_test();
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let mut ctx = running(Lifecycle::Exited, Health::None).with_eraser(eraser.clone());
    ctx.settings.env_file = Some(paths.env_file());
    ctx.settings.stack_dir = Some(paths.stack());
    ctx.stack = crate::test_support::embedded();
    let library = paths.stack().join("mounts/books/library");
    ctx = ctx.with_archives(crate::archive::Archiving {
        paths,
        vault: Arc::new(crate::app::fixtures::FakeArchive::roomy()),
    });
    assert!(std::fs::create_dir_all(&library).is_ok());
    assert!(std::fs::write(library.join("a.epub"), "a book").is_ok());
    let noted = crate::app::project::sparing::noted(&ctx, std::slice::from_ref(&library));
    assert!(noted.is_ok(), "{noted:?}");
    (crate::test_support::Holds::holding(ctx, dir), library)
}

#[tokio::test]
async fn an_uninstall_of_the_configuration_names_and_leaves_what_people_put_in() {
    let eraser = Erasing::willing();
    let (ctx, library) = shelving(&eraser);

    let listed = read(&ctx, Tier::Configuration).await;
    let named = listed.map(|manifest| named(&manifest, "library"));
    let stays: Vec<bool> = named
        .iter()
        .flatten()
        .map(|one| one.kept.is_some())
        .collect();
    assert_eq!(stays, [true]);
    let _ = confirmed(&ctx, Tier::Configuration).await;

    let left = eraser.left_standing();
    assert!(
        left.iter().any(|(_, kept)| kept.contains(&library)),
        "{left:?}"
    );
    let asked = eraser.asked();
    assert!(
        !asked.iter().any(|gone| library.starts_with(gone)),
        "{asked:?}"
    );
}

#[tokio::test]
async fn an_engine_that_cannot_be_reached_stops_no_uninstall_and_is_said() {
    let (mut ctx, _) = keeping();
    ctx.seams.engine = Arc::new(Reporting::absent());

    let asked = Removing::surveying(Tier::Services).confirmed(true);
    let done = answer(&ctx, asked).await;

    assert_eq!(done.map(|one| one.carried_over.unasked), Some(true));
}
