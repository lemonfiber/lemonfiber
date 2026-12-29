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
