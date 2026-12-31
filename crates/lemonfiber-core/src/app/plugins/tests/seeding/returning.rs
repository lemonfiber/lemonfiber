//! An update undone after the key it did not touch was replaced: the data comes back with the
//! key of then, and is given the one held now.

use lemonfiber_fixtures::pulled::Pulled;

use super::super::speaking::{released_at, UPSTREAM};
use super::super::updating::keeping::{files_in, rewritten};
use super::replacing::{installed, rotating, settled, starting_of};
use super::*;
use crate::app::plugins::tests::undo;
use crate::journal::Kind;

/// The seeded plugin's next version, on another image, its starting file shipped as
/// `starting`.
fn following(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = source(name, &moved_on(&seeded()));
    let _ = std::fs::create_dir_all(at.join("config/komga"));
    let _ = std::fs::write(
        at.join("config/komga/application.yml"),
        "komga:\n  api-key: {{secret:upstream-key}}\n",
    );
    at
}

/// `manifest` a version on, on another image.
fn moved_on(manifest: &str) -> String {
    manifest
        .replace(r#"version     = "1.2.0""#, r#"version     = "1.3.0""#)
        .replace(PINNED, REPINNED)
}

/// The machine updated, with the key of before the update and its stamp.
async fn updated(name: &str) -> (Ctx, String, Option<Instant>) {
    let (ctx, before) = installed(name).await;
    let ctx = ctx.with_http(released_at(REPINNED));
    let done = update(updating(&ctx, &following(&format!("{name}-next"))).await);
    assert!(
        done.as_ref().is_some_and(|one| one.install.recorded),
        "{done:#?}"
    );
    let at = journalled(&ctx)
        .iter()
        .find(|change| matches!(change.kind, Kind::Updated { .. }))
        .map(|change| change.at);
    (ctx, before, at)
}

/// `ctx` with its adapter answering as the one of before the update does.
fn answering_as_before(ctx: Ctx) -> Ctx {
    ctx.with_http(released_at(UPSTREAM))
        .with_images(Pulled::holding(Vec::new()))
}

/// As [`updated`], the key replaced since and the adapter answering as before the update.
async fn replaced_since(name: &str) -> (Ctx, String, Option<Instant>) {
    let (mut ctx, before, at) = updated(name).await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let _ = rotating(&ctx).await;
    assert_ne!(minted(&ctx), Some(before.clone()));
    (answering_as_before(ctx), before, at)
}

/// A key nobody replaced since is left as the data brings it back.
#[tokio::test(start_paused = true)]
async fn data_put_back_keeps_a_key_that_is_still_the_one_held() {
    let (ctx, before, at) = updated("returning-same").await;
    let ctx = answering_as_before(ctx);

    let back = undo(&ctx, at).await;

    assert!(back.is_ok(), "{back:?}");
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(
        std::fs::read_to_string(starting_of(&ctx)).ok(),
        Some(settled(&before))
    );
}

#[tokio::test(start_paused = true)]
async fn data_put_back_is_given_the_key_held_now() {
    let (ctx, before, at) = replaced_since("returning-key").await;

    let back = undo(&ctx, at).await;

    assert!(back.is_ok(), "{back:?}");
    let now = minted(&ctx).unwrap_or_default();
    assert_ne!(now, before);
    assert_eq!(
        std::fs::read_to_string(starting_of(&ctx)).ok(),
        Some(settled(&now))
    );
}

#[tokio::test(start_paused = true)]
async fn a_key_only_the_old_data_holds_refuses_the_undo_naming_it() {
    let (ctx, _, at) = replaced_since("returning-data").await;
    let shipped = crate::app::targets::layout(&ctx)
        .map(|paths| paths.earlier().join("komga/shipped/config/komga"));
    assert!(shipped.is_some_and(|at| std::fs::remove_dir_all(at).is_ok()));

    let refused = undo(&ctx, at).await.err();

    assert!(
        refused.is_some_and(|one| one.meaning.contains("komga:upstream-key")
            && one
                .remedies
                .iter()
                .any(|way| way.action.contains("Undo that replacement first")))
    );
}

/// Where the key was replaced twice since, only the newest replacement can be undone, so the
/// refusal says the update cannot be undone any more.
#[tokio::test(start_paused = true)]
async fn a_key_replaced_twice_since_says_the_update_cannot_be_undone_any_more() {
    let (mut ctx, before, at) = updated("returning-twice").await;
    let mut keys = vec![Some(before)];
    for seconds in [60, 120] {
        ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(seconds);
        let _ = rotating(&ctx).await;
        assert!(!keys.contains(&minted(&ctx)));
        keys.push(minted(&ctx));
    }
    let ctx = answering_as_before(ctx);
    let shipped = crate::app::targets::layout(&ctx)
        .map(|paths| paths.earlier().join("komga/shipped/config/komga"));
    assert!(shipped.is_some_and(|at| std::fs::remove_dir_all(at).is_ok()));

    let refused = undo(&ctx, at).await.err();

    assert!(
        refused.as_ref().is_some_and(|one| one
            .meaning
            .contains("this update cannot be undone any more")
            && one.meaning.contains("Nothing was changed")),
        "{refused:?}"
    );
}

/// A starting file the data brings back too large to read, or whose line is gone, stops the
/// undo, and the version it was to replace is on again.
#[tokio::test(start_paused = true)]
async fn a_restored_file_the_key_cannot_be_written_into_puts_the_newer_version_back() {
    let (ctx, _, at) = replaced_since("returning-line").await;
    let copy = crate::app::targets::layout(&ctx)
        .map(|paths| paths.earlier().join("komga/state/komga.tar.gz"))
        .unwrap_or_default();
    let starting = "config/komga/application.yml";
    assert!(files_in(&copy).contains_key(starting));
    let large = "#".repeat(1024 * 1024 + 1);
    for text in ["server: {}\n", large.as_str()] {
        rewritten(&copy, starting, Some(text));

        let refused = undo(&ctx, at).await.err();

        assert!(
            refused
                .as_ref()
                .and_then(|one| one.detail.as_ref())
                .is_some_and(|why| why.contains("application.yml could not be written")),
            "{refused:?}"
        );
        assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    }

    rewritten(&copy, starting, None);
    assert!(undo(&ctx, at).await.is_ok());
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// A key only the version kept declares is held while that version is, and goes with it.
#[tokio::test(start_paused = true)]
async fn a_key_the_newer_version_no_longer_has_is_held_until_the_older_one_goes() {
    let name = "returning-dropped";
    let (ctx, key) = installed(name).await;
    let ctx = ctx.with_http(released_at(REPINNED));
    let next = source("returning-dropped-next", &moved_on(&speaking()));
    let done = update(updating(&ctx, &next).await);
    assert_eq!(done.map(|one| one.install.recorded), Some(true));
    assert_eq!(minted(&ctx), Some(key));

    crate::test_support::settings_recorded(&ctx, &[("LEMONFIBER_PLUGIN_UNDO_DAYS", "0")]);
    let earlier = crate::app::targets::layout(&ctx)
        .map(|paths| paths.earlier().join("komga"))
        .unwrap_or_default();
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let held = std::fs::read(&journal).unwrap_or_default();
    assert!(std::fs::remove_file(&journal).is_ok());
    assert!(std::fs::create_dir(&journal).is_ok());
    crate::app::plugins::aside::swept(&ctx);
    assert!(minted(&ctx).is_some() && earlier.exists());

    assert!(std::fs::remove_dir(&journal).is_ok());
    assert!(std::fs::write(&journal, held).is_ok());
    crate::app::plugins::aside::swept(&ctx);
    assert!(minted(&ctx).is_none() && !earlier.exists());
}
