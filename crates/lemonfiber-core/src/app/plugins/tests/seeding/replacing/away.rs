//! Replacing a key, and putting the old one back, while the data location the service mounts is
//! not there: neither could start it again, so neither writes anything.

use super::stopping::{beside, noted, noting};
use super::*;
use crate::app::putting_back::undo;
use crate::ports::docker::Lifecycle;

#[tokio::test(start_paused = true)]
async fn a_key_is_not_replaced_where_its_service_could_not_start_again() {
    let (mut ctx, before) = beside("seeded-away", Lifecycle::Running).await;
    crate::test_support::drive_gone(&mut ctx);
    let told = noting(&mut ctx, None);

    let rehearsed = rotating(&ctx.clone().rehearsing()).await;
    let rotated = rotating(&ctx).await;

    let said = rehearsed.map(|one| format!("{:?}", one.settled));
    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("a real run would replace nothing")
                && said.contains("/Volumes/media is not there")),
        "{said:?}"
    );
    assert!(
        refusal(rotated.as_ref()).is_some_and(|said| said.contains("/Volumes/media")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
    assert!(noted(&told).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_replaced_key_is_not_put_back_where_its_service_could_not_start_again() {
    let (mut ctx, before) = beside("seeded-away-undone", Lifecycle::Running).await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let _ = rotating(&ctx).await;
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    let run = seeded_in(&ctx).map(|change| change.at);
    crate::test_support::drive_gone(&mut ctx);
    let told = noting(&mut ctx, None);

    let refused = undo(&ctx, run).await.err();

    assert!(
        refused.is_some_and(|refused| refused.meaning.contains("Nothing was put back")),
        "the undo was refused for the data location"
    );
    assert_eq!(minted(&ctx), Some(after.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
    assert!(noted(&told).is_empty());
}

/// A key taken back is replaced all the same, since an access ends with it: what reads it and
/// could not start again stays stopped, and is named with what starts it.
#[tokio::test(start_paused = true)]
async fn a_key_taken_back_leaves_what_could_not_start_again_stopped() {
    let (mut ctx, before) = beside("seeded-away-taken", Lifecycle::Running).await;
    crate::test_support::drive_gone(&mut ctx);
    let told = noting(&mut ctx, None);
    let register = crate::app::plugins::read_or_empty(&ctx);
    let Ok(stack) = ctx.stack.manifest() else {
        unreachable!("the carried stack has a manifest");
    };
    let project = crate::app::project::directory(&ctx);
    let fillers = crate::wiring::Fillers::of(
        &stack,
        register.installed(),
        &crate::wiring::Chosen::default(),
        project.as_deref(),
    );
    let Some(upstream) = fillers.service("komga") else {
        unreachable!("the plugin brings its upstream");
    };

    let amid = crate::app::credentials::Amid { fillers: &fillers };
    let rotated = crate::app::credentials::reminted(&ctx, upstream, &amid).await;

    assert!(
        rotated
            .as_ref()
            .is_some_and(|one| matches!(one.settled, Settled::Replaced { .. })),
        "{rotated:?}"
    );
    assert_ne!(minted(&ctx), Some(before));
    assert!(
        rotated
            .as_ref()
            .is_some_and(|rotation| rotation.consumers.iter().any(|one| {
                one.consumer == "komga"
                    && matches!(&one.reach, Reach::Pending { detail }
                        if detail.contains("stays so") && detail.contains("up --service komga"))
            })),
        "{rotated:?}"
    );
    assert!(noted(&told).iter().all(|(what, _)| *what == "stop"));
}
