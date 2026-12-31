//! Putting a replaced key back, in the order replacing it takes: the service whose settings
//! hold it stops, its file is read and written, and it starts again.

use super::stopping::{beside, environment_alone, leaving_once_written, noted, noting};
use super::*;
use crate::app::putting_back::{undo, Reversal};
use crate::instant::Instant;
use crate::ports::docker::Lifecycle;
use lemonfiber_fixtures::support::Reporting;

/// A context whose running upstream's key was replaced once, with the key it replaced, the
/// one that replaced it and the stamp of the replacement.
async fn replaced_once(name: &str) -> (Ctx, String, String, Option<Instant>) {
    let (ctx, before) = beside(name, Lifecycle::Running).await;
    Box::pin(started(&ctx)).await;
    Box::pin(replacing_once(ctx, before)).await
}

/// Start the upstream over the project `ctx` writes, so a later start finds every directory
/// it mounts made.
async fn started(ctx: &Ctx) {
    assert_eq!(
        crate::settings::restarting::restarted(ctx, &["komga".to_owned()]).await,
        None
    );
}

/// `ctx` with its upstream's key, `before`, replaced a minute in, as [`replaced_once`]
/// answers it.
async fn replacing_once(mut ctx: Ctx, before: String) -> (Ctx, String, String, Option<Instant>) {
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let _ = rotating(&ctx).await;
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    let run = seeded_in(&ctx).map(|change| change.at);
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(120);
    (ctx, before, after, run)
}

/// Whether anything `reversal` says beyond what went back contains `words`.
fn says(reversal: &Reversal, words: &str) -> bool {
    reversal
        .noted
        .iter()
        .any(|one| one.because.why().contains(words))
}

#[tokio::test(start_paused = true)]
async fn a_service_stops_before_its_old_key_is_written_back_and_starts_after() {
    let (mut ctx, before, after, run) = replaced_once("seeded-undone-stopped").await;
    let told = noting(&mut ctx, None);

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(reversal.is_ok(), "{reversal:?}");
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(
        noted(&told),
        vec![("stop", settled(&after)), ("up", settled(&before))]
    );
}

/// The start inside a replacement makes the directories the project mounts that are not
/// there yet, and journals them as the project's own under the stamp the replacement has.
#[tokio::test(start_paused = true)]
async fn a_replacement_whose_start_made_directories_too_is_the_run_its_stamp_names() {
    let (ctx, before) = beside("seeded-undone-upkeep", Lifecycle::Running).await;
    let (ctx, before, _, run) = Box::pin(replacing_once(ctx, before)).await;
    assert!(
        journalled(&ctx)
            .iter()
            .any(|change| Some(change.at) == run
                && change.operation == crate::app::project::OPERATION),
        "the start journalled nothing of its own"
    );

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(reversal.is_ok(), "{reversal:?}");
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
}

#[tokio::test(start_paused = true)]
async fn what_a_service_wrote_around_the_key_is_kept_putting_it_back() {
    let (mut ctx, before, after, run) = replaced_once("seeded-undone-around").await;
    let _ = std::fs::write(
        starting_of(&ctx),
        format!("{}  theme: dark\n", settled(&after)),
    );
    let _ = noting(
        &mut ctx,
        Some(format!("{}  theme: light\n", settled(&after))),
    );

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(reversal.is_ok(), "{reversal:?}");
    assert_eq!(
        read(&starting_of(&ctx)),
        format!("{}  theme: light\n", settled(&before))
    );
}

#[tokio::test(start_paused = true)]
async fn a_key_the_service_changed_as_it_stopped_refuses_the_undo_and_starts_it_again() {
    let (mut ctx, _, after, run) = replaced_once("seeded-undone-changed").await;
    let theirs = settled("chosen-since");
    let told = noting(&mut ctx, Some(theirs.clone()));

    let refused = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked)
        .await
        .err();

    assert!(
        refused.as_ref().is_some_and(|problem| problem
            .meaning
            .contains("holds something other than the value this change wrote")),
        "{refused:?}"
    );
    assert_eq!(minted(&ctx), Some(after.clone()));
    assert_eq!(
        noted(&told),
        vec![("stop", settled(&after)), ("up", theirs)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_that_neither_stops_nor_starts_refuses_the_undo_naming_what_starts_it() {
    let (mut ctx, _, after, run) = replaced_once("seeded-undone-unstopped").await;
    ctx.seams.runner = Keyed::answering(
        vec![
            ("stop", Ok(engine_refused("busy"))),
            ("up", Ok(engine_refused("no room"))),
        ],
        Ok(spoke("")),
    );

    let refused = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked)
        .await
        .err();

    assert!(
        refused.as_ref().is_some_and(|problem| {
            problem.meaning.contains("would not stop them: busy")
                && problem.detail.as_deref().is_some_and(|said| {
                    said.contains("no room")
                        && said.contains("lemonfiber up --service komga starts it")
                })
        }),
        "{refused:?}"
    );
    assert_eq!(minted(&ctx), Some(after.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
}

#[tokio::test(start_paused = true)]
async fn a_service_that_does_not_start_once_its_key_is_back_is_named_with_what_starts_it() {
    let (mut ctx, before, _, run) = replaced_once("seeded-undone-unstarted").await;
    ctx.seams.runner = Keyed::answering(vec![("up", Ok(engine_refused("no room")))], Ok(spoke("")));

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert_eq!(minted(&ctx), Some(before));
    assert!(
        reversal
            .as_ref()
            .is_ok_and(|one| says(one, "lemonfiber up --service komga starts it")),
        "{reversal:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_undo_names_the_service_it_would_stop_and_stops_nothing() {
    let (mut ctx, _, after, run) = replaced_once("seeded-undone-rehearsed").await;
    let told = noting(&mut ctx, None);
    ctx.dry_run = true;

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        reversal
            .as_ref()
            .is_ok_and(|one| says(one, "komga stops while its settings are written back")),
        "{reversal:?}"
    );
    assert_eq!(noted(&told), Vec::new());
    assert_eq!(minted(&ctx), Some(after));
}

#[tokio::test(start_paused = true)]
async fn an_undo_put_back_in_turn_writes_the_new_key_where_the_service_reads_it() {
    let (ctx, before, after, run) = replaced_once("seeded-undone-twice").await;
    let undone = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(read(&starting_of(&ctx)), settled(&before));

    let again = undo(
        &ctx,
        seeded_in(&ctx).map(|change| change.at),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;

    assert!(again.is_ok(), "{again:?}");
    assert_eq!(minted(&ctx), Some(after.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
}

#[tokio::test(start_paused = true)]
async fn a_replacement_another_followed_is_not_put_back_before_it() {
    let (ctx, _, _, run) = replaced_once("seeded-undone-older").await;
    let _ = rotating(&ctx).await;
    let latest = minted(&ctx).unwrap_or_default();

    let refused = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked)
        .await
        .err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.meaning.contains("was changed again since")),
        "{refused:?}"
    );
    assert_eq!(read(&starting_of(&ctx)), settled(&latest));
}

#[tokio::test(start_paused = true)]
async fn a_service_reading_the_key_from_its_environment_alone_is_started_again_on_the_old_one() {
    let (mut ctx, before) = environment_alone("seeded-undone-environment").await;
    started(&ctx).await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let _ = rotating(&ctx).await;
    let run = journalled(&ctx).last().map(|change| change.at);
    let told = noting(&mut ctx, None);

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(reversal.is_ok(), "{reversal:?}");
    assert_eq!(minted(&ctx), Some(before));
    let words: Vec<&str> = noted(&told).iter().map(|(word, _)| *word).collect();
    assert_eq!(words, vec!["up"]);
}

/// A context whose upstream reads its key from its environment alone, that key replaced
/// once, with the key it replaced, the one that replaced it and the stamp.
async fn environment_replaced(name: &str) -> (Ctx, String, String, Option<Instant>) {
    let (mut ctx, before) = Box::pin(environment_alone(name)).await;
    started(&ctx).await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let _ = Box::pin(rotating(&ctx)).await;
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    let run = journalled(&ctx).last().map(|change| change.at);
    (ctx, before, after, run)
}

#[tokio::test(start_paused = true)]
async fn a_replacement_is_not_put_back_where_what_runs_cannot_be_read() {
    for (replaced, alone) in [
        (replaced_once("seeded-undone-unread").await, false),
        (
            environment_replaced("seeded-undone-unread-environment").await,
            true,
        ),
    ] {
        let (mut ctx, _, after, run) = replaced;
        ctx.seams.engine = Arc::new(Reporting::absent());
        let told = noting(&mut ctx, None);

        let refused = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked)
            .await
            .err();

        assert!(
            refused
                .as_ref()
                .is_some_and(|problem| problem.meaning.contains("what runs could not be read")),
            "{alone}: {refused:?}"
        );
        assert_eq!(minted(&ctx), Some(after.clone()));
        assert!(alone || read(&starting_of(&ctx)) == settled(&after));
        assert_eq!(noted(&told), Vec::new());
    }
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_undo_says_what_runs_could_not_be_read() {
    let (mut ctx, _, _, run) = replaced_once("seeded-undone-unread-rehearsed").await;
    ctx.seams.engine = Arc::new(Reporting::absent());
    ctx.dry_run = true;

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        reversal.as_ref().is_ok_and(|one| says(
            one,
            "would put nothing back, since what runs could not be read"
        )),
        "{reversal:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_not_known_to_run_once_the_old_key_is_back_is_named_with_what_starts_it() {
    let (mut ctx, before, after, run) = environment_replaced("seeded-undone-unseen").await;
    leaving_once_written(&mut ctx, &after);

    let reversal = undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert_eq!(minted(&ctx), Some(before));
    assert!(
        reversal
            .as_ref()
            .is_ok_and(|one| says(one, "it may still run on the old value")
                && says(one, "lemonfiber up --service komga starts it")),
        "{reversal:?}"
    );
}
