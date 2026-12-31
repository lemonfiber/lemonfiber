//! A replacement counted only once its service takes it: asked for, put back where it is
//! refused, and settled by a later seed where nothing answered.

use super::*;
use crate::app::credentials::{replacements_settled, Amid};

/// Komga's starting file, setting the administrator's password at its first start.
const STARTING: &str = "komga:\n  password: {{secret:admin-password}}\n";

/// A context the plugin is installed into with a starting file that names the password, both
/// its services running, and its adapter answering `owner` in turn from now on.
async fn standing(name: &str, owner: &[&str]) -> Ctx {
    let mut ctx = installed(name, &administered(), Some(STARTING)).await;
    answering(&mut ctx, owner);
    ctx
}

/// `ctx`'s starting file as it stands.
fn starting(ctx: &Ctx) -> String {
    read(&stack_of(ctx).join("config/komga/application.yml"))
}

/// The secret store as it is written.
fn store(ctx: &Ctx) -> String {
    crate::settings::secrets_at(ctx)
        .map(|at| read(&at))
        .unwrap_or_default()
}

/// What a seed says of the replacements not settled yet.
async fn settling(ctx: &Ctx) -> Vec<State> {
    let register = super::super::super::super::read(ctx).unwrap_or_default();
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    assert!(manifest.is_some(), "the stack's manifest reads");
    let Some(manifest) = manifest else {
        return Vec::new();
    };
    let fillers = crate::app::targets::fillers_here(ctx, &manifest);
    replacements_settled(ctx, register.installed(), &Amid { fillers: &fillers })
        .await
        .into_iter()
        .map(|one| one.state)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_password_the_service_does_not_take_is_put_back_everywhere_and_not_called_replaced() {
    let ctx = standing("claimed-untaken", &["theirs", "ours"]).await;
    let (before, handed, started) = (held(&ctx), upstream(&ctx), starting(&ctx));

    let rotated = rotating(&ctx).await;

    let said = rotated.as_ref().map(|one| match &one.settled {
        Settled::Refused { detail } => detail.why(),
        other => format!("{other:?}"),
    });
    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("komga did not take the new value")
                && said
                    .contains("The old value is back and komga takes it. Nothing was replaced.")),
        "{said:?}"
    );
    assert!(same(&held(&ctx), &before));
    assert!(same(&upstream(&ctx), &handed));
    assert!(same(&starting(&ctx), &started));
    assert!(!store(&ctx).contains("unproven"), "it is not left in doubt");
}

#[tokio::test(start_paused = true)]
async fn a_password_put_back_that_the_service_does_not_take_either_is_said_so() {
    let ctx = standing("claimed-untaken-both", &["theirs"]).await;
    let before = held(&ctx);

    let rotated = rotating(&ctx).await;

    assert!(
        rotated.as_ref().is_some_and(|one| matches!(&one.settled,
            Settled::Refused { detail } if detail.why().contains("does not take that one either"))),
        "{rotated:?}"
    );
    assert!(same(&held(&ctx), &before));
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_after_one_was_put_back_says_the_service_may_read_it_only_when_set_up() {
    let mut ctx = standing("claimed-untaken-rehearsed", &["theirs", "ours"]).await;
    let _ = rotating(&ctx).await;
    ctx.dry_run = true;

    let rehearsed = rotating(&ctx).await;

    assert!(
        rehearsed.as_ref().is_some_and(|one| matches!(&one.settled,
            Settled::Rehearsed { detail, .. } if detail.contains("only when it is first set up"))),
        "{rehearsed:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_password_the_service_takes_is_replaced_and_left_in_no_doubt() {
    let ctx = standing("claimed-taken", &["ours"]).await;
    let before = held(&ctx);

    let rotated = rotating(&ctx).await;

    assert!(
        rotated
            .as_ref()
            .is_some_and(|one| matches!(one.settled, Settled::Replaced { .. })),
        "{rotated:?}"
    );
    assert!(!same(&held(&ctx), &before));
    let store = store(&ctx);
    assert!(!store.contains("unproven") && !store.contains("unwritten"));
}

#[tokio::test(start_paused = true)]
async fn a_service_that_does_not_answer_leaves_the_new_password_in_force_and_in_doubt() {
    let mut ctx = standing("claimed-unanswered", &["quiet"]).await;
    let before = held(&ctx);

    let rotated = rotating(&ctx).await;

    assert!(
        rotated.as_ref().is_some_and(|one| matches!(&one.settled,
            Settled::ReplacedUnproven { detail }
                if detail.contains("it is not known whether komga takes it")
                    && detail.contains("lemonfiber undo "))),
        "{rotated:?}"
    );
    let after = held(&ctx);
    assert!(!same(&after, &before));
    assert!(store(&ctx).contains("unproven"));

    answering(&mut ctx, &["ours"]);
    assert_eq!(settling(&ctx).await, [State::Wired]);
    assert!(same(&held(&ctx), &after));
    assert!(!store(&ctx).contains("unproven"));
    assert!(settling(&ctx).await.is_empty(), "it is settled once");
}

/// The store keeps one value beside the one in force: were it replaced again now, the one the
/// service took would be gone.
#[tokio::test(start_paused = true)]
async fn a_password_in_doubt_is_not_replaced_again_and_the_one_before_it_stays_kept() {
    let mut ctx = standing("claimed-unanswered-again", &["quiet"]).await;
    let (before, handed, started) = (held(&ctx), upstream(&ctx), starting(&ctx));
    let _ = rotating(&ctx).await;
    let after = held(&ctx);

    let again = rotating(&ctx).await;

    assert!(
        again.as_ref().is_some_and(|one| matches!(&one.settled,
            Settled::ReplacedUnproven { detail } if detail.contains("was not replaced again")
                && detail.contains("lemonfiber seed asks komga again")
                && detail.contains("lemonfiber undo "))),
        "{again:?}"
    );
    assert!(same(&held(&ctx), &after));

    answering(&mut ctx, &["theirs", "ours"]);
    let _ = settling(&ctx).await;
    assert!(same(&held(&ctx), &before));
    assert!(same(&upstream(&ctx), &handed));
    assert!(same(&starting(&ctx), &started));
}

/// Without the record of when it was replaced nothing can be asked or put back, so nothing
/// is made in its place either.
#[tokio::test(start_paused = true)]
async fn a_password_in_doubt_whose_record_is_gone_is_not_replaced_again() {
    let ctx = standing("claimed-unanswered-unrecorded", &["quiet"]).await;
    let _ = rotating(&ctx).await;
    let after = held(&ctx);
    let journal = crate::app::targets::layout(&ctx).map(|paths| paths.journal());
    assert!(journal.is_some_and(|at| std::fs::remove_file(at).is_ok()));

    let again = rotating(&ctx).await;

    assert!(
        again.as_ref().is_some_and(|one| matches!(&one.settled,
            Settled::ReplacedUnproven { detail } if detail.contains("could not be read"))),
        "{again:?}"
    );
    assert!(same(&held(&ctx), &after));
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_over_a_password_in_doubt_says_that_one_is_settled_first() {
    let mut ctx = standing("claimed-unanswered-again-rehearsed", &["quiet"]).await;
    let _ = rotating(&ctx).await;
    ctx.dry_run = true;

    let rehearsed = rotating(&ctx).await;

    assert!(
        rehearsed.as_ref().is_some_and(|one| matches!(&one.settled,
            Settled::Rehearsed { detail, .. } if detail.contains("is not settled yet"))),
        "{rehearsed:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_later_seed_puts_back_a_password_the_service_turns_out_not_to_take() {
    let mut ctx = standing("claimed-unanswered-refused", &["quiet"]).await;
    let before = held(&ctx);
    let _ = rotating(&ctx).await;
    assert!(!same(&held(&ctx), &before));

    answering(&mut ctx, &["theirs", "ours"]);
    let settled = settling(&ctx).await;

    assert!(
        matches!(settled.as_slice(), [State::Failed { detail }]
            if detail.contains("Nothing was replaced")),
        "{settled:?}"
    );
    assert!(same(&held(&ctx), &before));
}

/// A run cut off once the store held the new password and before any file did: the adapter
/// still signs in with the old one, which says nothing of the new one.
#[tokio::test(start_paused = true)]
async fn a_replacement_cut_off_before_its_files_were_written_is_written_before_it_is_asked_about() {
    let mut ctx = standing("claimed-cut-off", &["quiet"]).await;
    let (before, handed, started) = (held(&ctx), upstream(&ctx), starting(&ctx));
    let _ = rotating(&ctx).await;
    let after = held(&ctx).unwrap_or_default();
    assert!(!same(&Some(&after), &before.as_ref()));
    let _ = std::fs::write(
        stack_of(&ctx).join("config/komga-adapter/upstream.json"),
        &handed,
    );
    let _ = std::fs::write(
        stack_of(&ctx).join("config/komga/application.yml"),
        &started,
    );
    let at = crate::settings::secrets_at(&ctx).unwrap_or_default();
    let cut = store(&ctx).replacen("\"unproven\"", "\"unwritten\": true, \"unproven\"", 1);
    assert!(std::fs::write(&at, cut).is_ok());

    answering(&mut ctx, &["ours"]);
    assert_eq!(settling(&ctx).await, [State::Wired]);

    assert!(same(&held(&ctx).as_ref(), &Some(&after)));
    assert!(upstream(&ctx).contains(&after), "the adapter is handed it");
    assert!(starting(&ctx).contains(&after), "the file holds it");
    let store = store(&ctx);
    assert!(!store.contains("unproven") && !store.contains("unwritten"));
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_seed_settles_nothing() {
    let mut ctx = standing("claimed-unanswered-rehearsed", &["quiet"]).await;
    let _ = rotating(&ctx).await;
    answering(&mut ctx, &["ours"]);
    ctx.dry_run = true;

    assert!(settling(&ctx).await.is_empty());
    assert!(store(&ctx).contains("unproven"));
}

/// An adapter answers later than the service behind it starts. It is waited for: the service
/// stops once and starts once, the adapter starts after it, and nothing is put back while it
/// has not answered.
#[tokio::test(start_paused = true)]
async fn an_adapter_that_answers_late_is_waited_for_and_nothing_is_put_back_meanwhile() {
    let mut ctx = standing("claimed-taken-late", &["quiet", "quiet", "ours"]).await;
    let before = held(&ctx);
    let events: Arc<std::sync::Mutex<Vec<&str>>> = Arc::default();
    let noting = |what: &'static str| {
        let events = Arc::clone(&events);
        move || {
            if let Ok(mut events) = events.lock() {
                events.push(what);
            }
        }
    };
    ctx.seams.runner = Arc::new(
        Recording::answering(Ok(spoke("")))
            .on("stop", noting("stop"))
            .on("up", noting("up")),
    );

    let rotated = rotating(&ctx).await;

    assert!(
        rotated
            .as_ref()
            .is_some_and(|one| matches!(one.settled, Settled::Replaced { .. })),
        "{rotated:?}"
    );
    assert!(!same(&held(&ctx), &before));
    let events = events.lock().map(|events| events.clone());
    assert_eq!(events.unwrap_or_default(), ["stop", "up", "up"]);
}

/// A run is known by its second, and undoing one undoes all of the plugin's in it. A password
/// refused in the second the plugin was installed in stays in force, said with why, and the
/// install stays.
#[tokio::test(start_paused = true)]
async fn a_password_refused_in_the_second_of_another_change_is_not_put_back_with_it() {
    let mut ctx = installed("claimed-untaken-second", &administered(), Some(STARTING)).await;
    let second = Arc::clone(&ctx.seams.clock);
    answering(&mut ctx, &["theirs"]);
    ctx.seams.clock = second;
    let before = held(&ctx);

    let rotated = rotating(&ctx).await;

    assert!(
        rotated.as_ref().is_some_and(|one| matches!(&one.settled,
            Settled::ReplacedUnproven { detail }
                if detail.contains("could not be put back")
                    && detail.contains("in the same second"))),
        "{rotated:?}"
    );
    assert!(!same(&held(&ctx), &before));
    assert_eq!(
        counted(reading(&ctx).await),
        Some(1),
        "it is still installed"
    );
}
