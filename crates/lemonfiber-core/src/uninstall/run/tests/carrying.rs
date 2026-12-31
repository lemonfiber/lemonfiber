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
    ctx.settings.stack_dir = Some(project.path().to_path_buf());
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
async fn files_that_are_to_stay_in_their_volume_are_not_read() {
    let (mut ctx, volumes) = keeping();
    ctx.seams.trees = Handing::unpacking_nothing();

    assert_eq!(refused(&ctx, Tier::Services, true).await, None);
    assert!(volumes.handed_over().is_empty());
}

#[tokio::test]
async fn a_removal_that_takes_no_container_carries_nothing_over() {
    let (ctx, volumes) = keeping();

    assert_eq!(refused(&ctx, Tier::Stop, false).await, None);
    assert!(volumes.handed_over().is_empty());
}
