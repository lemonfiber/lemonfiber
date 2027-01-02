//! A guard installed at another copy than this build's, brought to it by the acts that move
//! the guards.

use super::*;
use crate::plugin::first_party::{EMBEDDED, holds};
use crate::test_support::aged;

/// A machine with both guards installed, each at a copy an earlier release shipped.
async fn both_behind(name: &str) -> Ctx {
    let ctx = unmoved(name);
    assert_eq!(
        super::super::taken_alone(&ctx, &manifest(&ctx)).await,
        both_moved()
    );
    for guard in [DECLINE, GATE] {
        aged(&ctx, guard, |_| ());
    }
    ctx
}

/// The guards of `ctx` at this build's copy.
fn at_this_copy(ctx: &Ctx) -> Vec<String> {
    crate::app::plugins::read_or_empty(ctx)
        .installed()
        .iter()
        .filter(|one| holds(EMBEDDED, one))
        .map(|one| one.plugin.clone())
        .collect()
}

/// Both are updated with no yes of their own, once; the update is made for good, so an undo
/// of it is refused, naming the release; and a rehearsal reads them and updates neither.
#[tokio::test]
async fn a_guard_that_is_behind_is_updated_for_good_by_the_next_act() {
    let ctx = both_behind("guards-behind").await;
    let stack = manifest(&ctx);

    let read = super::super::rehearsed(&ctx, &stack).await;
    assert!(at_this_copy(&ctx).is_empty());
    let first = super::super::taken_alone(&ctx, &stack).await;
    let second = super::super::taken_alone(&ctx, &stack).await;

    let said = |moved: &[Moved]| -> Vec<(String, bool, bool)> {
        moved
            .iter()
            .map(|one| (one.plugin.clone(), one.from.is_some(), one.taken))
            .collect()
    };
    assert_eq!(
        said(&read),
        vec![
            (DECLINE.to_owned(), true, false),
            (GATE.to_owned(), true, false)
        ]
    );
    assert_eq!(
        said(&first),
        vec![
            (DECLINE.to_owned(), true, true),
            (GATE.to_owned(), true, true)
        ],
        "{first:?}"
    );
    assert!(second.is_empty(), "{second:?}");
    assert_eq!(
        at_this_copy(&ctx),
        vec![DECLINE.to_owned(), GATE.to_owned()]
    );
    assert_eq!(moves_journalled(&ctx).len(), 4);
    let undone = crate::app::putting_back::undo(
        &ctx,
        Some(moved_at(&ctx, GATE)),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;
    assert_eq!(
        refused(&undone).map(|(code, _)| code),
        Some(crate::error::codes::undo::MOVED_FOR_GOOD)
    );
}

/// One whose new copy does not hold is put back at the copy it was at, and says why.
#[tokio::test]
async fn a_guard_whose_new_copy_does_not_hold_keeps_the_one_it_runs() {
    let ctx = both_behind("guards-behind-unheld")
        .await
        .with_http(answering(false));

    let moved = super::super::taken_alone(&ctx, &manifest(&ctx)).await;

    assert_eq!(moved.len(), 2);
    assert!(
        moved.iter().all(|one| !one.taken
            && one
                .why
                .as_ref()
                .is_some_and(|why| why.why().starts_with("its update was put back"))),
        "{moved:?}"
    );
    assert_eq!(installed(&ctx), vec![DECLINE.to_owned(), GATE.to_owned()]);
    assert!(at_this_copy(&ctx).is_empty());
}

/// One whose capability the operator gave to another filler is left by every such act and
/// is on offer in an update of the stack instead.
#[tokio::test]
async fn a_guard_given_away_is_left_to_an_update_of_the_stack() {
    let ctx = both_behind("guards-behind-given-away").await;
    gate_given_away(&ctx);
    let stack = with_another_gate(&ctx);

    let by_an_act: Vec<String> = super::super::on_offer(&ctx, &stack)
        .await
        .into_iter()
        .map(|one| one.plugin)
        .collect();
    let by_an_update: Vec<String> = crate::app::plugins::moving_in::on_offer(&ctx, &stack)
        .await
        .into_iter()
        .filter(|one| one.from.is_some())
        .map(|one| one.plugin)
        .collect();

    assert_eq!(by_an_act, vec![DECLINE.to_owned()]);
    assert_eq!(by_an_update, vec![GATE.to_owned()]);
}

/// Two plugins updated in one act create the proxy again once, when the act ends, and
/// neither update does so itself.
#[tokio::test]
async fn an_act_updating_several_plugins_creates_the_proxy_again_once() {
    let mut ctx = both_behind("guards-behind-proxied").await;
    let runner = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
        lemonfiber_fixtures::support::spoke(""),
    )));
    ctx.seams.runner = runner.clone();
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["caddy"], Lifecycle::Running, Health::Healthy)
            .labelled("caddy", Some("another entry"), &[])
            .over(Arc::new(running(&[GATE, DECLINE]))),
    );
    let created = || {
        runner
            .seen()
            .iter()
            .filter(|argv| {
                argv.iter().any(|word| word == "up")
                    && argv.last().is_some_and(|last| last == "caddy")
            })
            .count()
    };
    let before = crate::app::plugins::read_or_empty(&ctx)
        .installed()
        .to_vec();

    let moved = super::super::taken_alone(&ctx, &manifest(&ctx)).await;
    let by_the_updates = created();
    crate::seed::run::republished_since(&ctx, &before).await;

    assert_eq!(moved.iter().filter(|one| one.taken).count(), 2, "{moved:?}");
    assert_eq!((by_the_updates, created()), (0, 1), "{:?}", runner.seen());
    let now = crate::app::plugins::read_or_empty(&ctx)
        .installed()
        .to_vec();
    crate::seed::run::republished_since(&ctx, &now).await;
    assert_eq!(created(), 1, "nothing changed since");
}

/// Neither is moved while an update that was cut off cannot be settled, and each says so.
#[tokio::test]
async fn no_guard_is_moved_over_an_update_that_cannot_be_settled() {
    let ctx = both_behind("guards-behind-cut-off").await;
    let at = crate::app::targets::layout(&ctx)
        .map(|paths| paths.earlier().join("kiosk.coming"))
        .unwrap_or_default();
    assert!(std::fs::create_dir_all(&at).is_ok());
    assert!(std::fs::write(at.join("about.json"), "not a record").is_ok());

    let moved = super::super::taken_alone(&ctx, &manifest(&ctx)).await;

    assert_eq!(moved.len(), 2);
    assert!(
        moved.iter().all(|one| !one.taken && one.why.is_some()),
        "{moved:?}"
    );
    assert!(at_this_copy(&ctx).is_empty());
    assert!(at.join("about.json").exists());
}

/// One under a service whose files cannot be copied out first is left as it is, naming that
/// service and what to do, and the other is updated all the same.
#[tokio::test]
async fn a_guard_under_files_that_cannot_come_along_waits_alone() {
    let mut ctx = both_behind("guards-behind-housing").await;
    let register = crate::app::plugins::read_or_empty(&ctx);
    let host = register
        .installed()
        .iter()
        .filter(|one| one.plugin == DECLINE)
        .flat_map(|one| &one.services)
        .map(|placed| placed.service.clone())
        .next()
        .unwrap_or_default();
    let overlay = crate::app::project::directory(&ctx)
        .unwrap_or_default()
        .join("overlay.yml");
    let beside = format!(
        "services:\n  reader:\n    image: reader:1\n    network_mode: \"service:{host}\"\n"
    );
    assert!(std::fs::write(&overlay, beside).is_ok());
    ctx.settings.overlays = vec![overlay];
    let volume = lemonfiber_fixtures::volumed::Volumed::given(1);
    let volumes = lemonfiber_fixtures::volumed::Volumed::holding(&[(
        volume.as_str(),
        &[("Author/a.epub", "a book")],
    )]);
    volumes.had("id-reader", &volume, "/library");
    ctx.seams.engine_volumes = volumes;
    ctx.seams.engine =
        Arc::new(running(&[GATE, DECLINE, "reader"]).within("reader", &format!("id-{host}")));

    let moved = super::super::taken_alone(&ctx, &manifest(&ctx)).await;

    let taken: Vec<(&str, bool)> = moved
        .iter()
        .map(|one| (one.plugin.as_str(), one.taken))
        .collect();
    assert_eq!(taken.len(), 2, "{moved:?}");
    assert!(
        taken.contains(&(GATE, true)) && taken.contains(&(DECLINE, false)),
        "{moved:?}"
    );
    let why = moved
        .iter()
        .filter(|one| !one.taken)
        .filter_map(|one| one.why.as_ref())
        .map(crate::error::Reason::why)
        .next()
        .unwrap_or_default();
    assert!(
        why.contains("the files reader keeps could not come along")
            && why.contains("lemonfiber down --service reader"),
        "{why}"
    );
}
