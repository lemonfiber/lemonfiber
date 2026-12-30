use std::sync::Arc;

use lemonfiber_fixtures::announcing::{by_hand, Watched};
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;

use super::super::super::filtering::tests::journal;
use super::super::super::fixtures::{declaring, installed, unkeyed};
use crate::app::{AnnounceAction, Ctx, DraftedFilter, DraftedLimit, FilterAction, Outcome, Which};
use crate::error::codes::seed;
use crate::model::{AnnounceFiltered, AnnounceReport, OriginalState, ProofState};
use crate::ports::service::AnnounceWants;
use crate::test_support::adapted::{path_of, refused};
use crate::test_support::announcing::serving;

const WATCHER: &str = "autobrr";
const ANNOUNCING: &str = "release.announce";

/// A machine whose watcher is `watcher`, speaking `speaks` where it is given.
fn machine(project: &Scratch, watcher: &Arc<Watched>, speaks: Option<&str>) -> Ctx {
    let silent = Fake::by_path(Vec::new());
    let ctx = match speaks {
        Some(speaks) => declaring(project, WATCHER, (ANNOUNCING, speaks), &[], silent),
        None => installed(project, WATCHER, ANNOUNCING, &[], silent),
    };
    let mut ctx = ctx
        .with_http(serving(watcher))
        .with_random(Arc::new(Chance::cycling()));
    ctx.settings.stack_dir = Some(project.join("data").join("stack"));
    ctx
}

async fn asked(ctx: &Ctx, action: AnnounceAction) -> Result<AnnounceReport, crate::error::Code> {
    match super::super::answered(ctx, action).await {
        Ok(Outcome::Announce(report)) => Ok(report),
        Ok(_) => Err(crate::error::codes::read::NO_SUCH_READ),
        Err(problem) => Err(problem.code),
    }
}

fn save(replaces: Option<(&str, &str)>) -> AnnounceAction {
    saving(replaces, true)
}

fn saving(replaces: Option<(&str, &str)>, confirm: bool) -> AnnounceAction {
    AnnounceAction::Filter(FilterAction::Save {
        drafted: Box::new(DraftedFilter {
            name: "films".to_owned(),
            enabled: true,
            trackers: vec!["tracker".to_owned()],
            destination: "Films".to_owned(),
            limit: Some(DraftedLimit {
                grabs: 5.into(),
                per: "day".to_owned(),
            }),
            wants: AnnounceWants::default(),
            priority: 0,
        }),
        replaces: replaces.map(|(id, revision)| (id.to_owned(), revision.to_owned())),
        confirm,
    })
}

fn remove() -> AnnounceAction {
    AnnounceAction::Filter(FilterAction::Remove {
        which: Which::Name("films".to_owned()),
        revision: None,
        confirm: true,
    })
}

#[tokio::test]
async fn a_filter_saved_is_handed_over_at_once_and_reads_as_the_watcher_holds_it() {
    let project = Scratch::new("keeping-saved");
    let watcher = Arc::new(Watched::default());
    let ctx = machine(&project, &watcher, None);
    let report = asked(&ctx, save(None)).await;
    assert!(
        report.as_ref().is_ok_and(|report| matches!(
            &report.filtered,
            Some(AnnounceFiltered::Kept {
                handed_over: true,
                why: None,
                ..
            })
        ) && report.choices.is_some()
            && matches!(report.filters.as_slice(), [one]
                if one.held.is_none() && one.kept.as_ref().is_some_and(|kept| kept.handed_over))),
        "{report:?}"
    );
    assert_eq!(watcher.holds(), [("films".to_owned(), true)]);
    let report = asked(&ctx, remove()).await;
    assert!(report.is_ok_and(|report| report.leaving.is_empty()
        && matches!(
            report.filtered,
            Some(AnnounceFiltered::Removed {
                handed_over: true,
                why: None,
                ..
            })
        )));
    assert!(watcher.holds().is_empty());
}

#[tokio::test]
async fn a_filter_the_watcher_does_not_have_yet_says_why_and_so_does_one_it_did_not_let_go() {
    let project = Scratch::new("keeping-waiting");
    let watcher = Arc::new(Watched::default());
    let ctx = machine(&project, &watcher, None);
    watcher.silent(&["use_filters"]);
    let report = asked(&ctx, save(None)).await;
    assert!(
        report.as_ref().is_ok_and(|report| matches!(
            &report.filtered,
            Some(AnnounceFiltered::Kept {
                handed_over: false,
                why: Some(_),
                ..
            })
        ) && matches!(report.filters.as_slice(), [one]
            if one.held.is_none() && one.kept.as_ref().is_some_and(|kept| !kept.handed_over))),
        "{report:?}"
    );
    watcher.silent(&[]);
    assert_eq!(crate::automations::filters_rehanded(&ctx).await, None);
    assert_eq!(watcher.holds(), [("films".to_owned(), true)]);
    watcher.silent(&["use_filters"]);
    let report = asked(&ctx, remove()).await;
    assert!(report.is_ok_and(|report| report.leaving.len() == 1
        && matches!(
            report.filtered,
            Some(AnnounceFiltered::Removed {
                handed_over: false,
                why: Some(_),
                ..
            })
        )));
}

#[tokio::test]
async fn while_the_watcher_does_not_answer_each_filter_kept_reads_as_grabbing_nothing() {
    let project = Scratch::new("keeping-unanswered");
    let watcher = Arc::new(Watched::default());
    let ctx = machine(&project, &watcher, None);
    assert!(asked(&ctx, save(None)).await.is_ok());
    watcher.silent(&["filters", "choices", "use_filters"]);
    let report = asked(&ctx, AnnounceAction::Show).await;
    assert!(
        report
            .as_ref()
            .is_ok_and(|report| report.proof.state == ProofState::Unknown
                && report.choices.is_none()
                && matches!(report.filters.as_slice(), [one] if one.held.is_some())),
        "{report:?}"
    );
}

#[tokio::test]
async fn a_plugin_that_makes_no_filters_yet_is_named_and_asked_nothing_and_nothing_is_kept() {
    let project = Scratch::new("keeping-behind");
    let watcher = Arc::new(Watched::default());
    let ctx = machine(&project, &watcher, Some("release.announce@1"));
    for action in [save(None), remove()] {
        assert_eq!(asked(&ctx, action).await.err(), Some(seed::SERVICE_BEHIND));
    }
    crate::automations::kept_as(&ctx, &crate::test_support::an_announce_rule("films"));
    let why = crate::automations::filters_rehanded(&ctx).await;
    assert!(why.is_some_and(|why| why.contains("use_filters came at minor 1")));
    let report = asked(&ctx, AnnounceAction::Show).await;
    assert!(report.is_ok_and(|report| report.choices.is_none()));
    assert!(watcher.told().is_empty());
}

#[tokio::test]
async fn an_undone_take_over_names_the_original_first_and_ends_with_it_on_and_the_copy_gone() {
    let project = Scratch::new("keeping-undone");
    let watcher = Arc::new(Watched::with(vec![by_hand("7", true)]));
    let mut ctx = machine(&project, &watcher, None);
    let taken = asked(&ctx, save(Some(("7", "read")))).await;
    assert!(
        taken
            .as_ref()
            .is_ok_and(|report| report.filters.iter().any(|one| one
                .kept
                .as_ref()
                .and_then(|kept| kept.original.as_ref())
                .is_some_and(|original| original.state == OriginalState::Off))),
        "{taken:?}"
    );
    let at = ctx.stamp();
    ctx.dry_run = true;
    let told =
        crate::app::putting_back::undo(&ctx, Some(at), &crate::app::putting_back::Agreed::Unasked)
            .await;
    assert!(
        told.as_ref().is_ok_and(|told| told
            .noted
            .iter()
            .any(|one| one.target == "by hand" && one.because.why().contains("switched on again"))),
        "{told:?}"
    );
    ctx.dry_run = false;
    let undone =
        crate::app::putting_back::undo(&ctx, Some(at), &crate::app::putting_back::Agreed::Unasked)
            .await;
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(watcher.holds(), [("by hand".to_owned(), true)]);
    assert!(!watcher.had_both());
}

#[tokio::test]
async fn an_undo_the_watcher_does_not_answer_says_so_and_is_finished_later() {
    let project = Scratch::new("keeping-undo-unanswered");
    let watcher = Arc::new(Watched::with(vec![by_hand("7", true)]));
    let ctx = machine(&project, &watcher, None);
    assert!(asked(&ctx, save(Some(("7", "read")))).await.is_ok());
    watcher.silent(&["filters", "use_filters", "switch_original"]);
    let undone = crate::app::putting_back::undo(
        &ctx,
        Some(ctx.stamp()),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;
    assert!(
        undone.as_ref().is_ok_and(|undone| undone
            .noted
            .iter()
            .any(|one| one.because.why().contains("does not have all of it yet"))),
        "{undone:?}"
    );
    watcher.silent(&[]);
    assert_eq!(crate::automations::filters_rehanded(&ctx).await, None);
    assert_eq!(watcher.holds(), [("by hand".to_owned(), true)]);
}

/// A copy may carry its original's name, so bringing it back beside that original is no second
/// filter of the name.
#[tokio::test]
async fn an_undo_brings_a_copy_back_beside_the_original_it_shares_its_name_with() {
    let project = Scratch::new("keeping-undo-shared-name");
    let mut films = by_hand("7", true);
    films.name = "films".to_owned();
    let watcher = Arc::new(Watched::with(vec![films]));
    let mut ctx = machine(&project, &watcher, None);
    assert!(asked(&ctx, save(Some(("7", "read")))).await.is_ok());
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    assert!(asked(&ctx, remove()).await.is_ok());

    let changes = journal(&ctx);
    let removal: Vec<&crate::journal::Change> = changes.iter().skip(1).collect();
    assert_eq!(
        crate::automations::held_elsewhere(&ctx, &removal).await,
        None
    );
    let undone = crate::app::putting_back::undo(
        &ctx,
        Some(ctx.stamp()),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;
    assert!(undone.is_ok(), "{undone:?}");
    let films = |on| ("films".to_owned(), on);
    assert_eq!(watcher.holds(), [films(false), films(true)]);
    assert!(!watcher.had_both());
}

#[tokio::test]
async fn an_undo_that_would_name_a_filter_like_one_made_in_the_watchers_screen_is_refused() {
    let project = Scratch::new("keeping-undo-named");
    let watcher = Arc::new(Watched::default());
    let mut ctx = machine(&project, &watcher, None);
    assert!(asked(&ctx, save(None)).await.is_ok());
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    assert!(asked(&ctx, remove()).await.is_ok());
    let mut films = by_hand("7", true);
    films.name = "films".to_owned();
    watcher.changed(|filters| filters.push(films));
    let changes = journal(&ctx);
    let removal: Vec<&crate::journal::Change> = changes.iter().skip(1).collect();
    let refused = crate::automations::held_elsewhere(&ctx, &removal).await;
    assert!(refused.is_some_and(|(target, why)| target == "films" && why.contains("second filter")));
    assert_eq!(crate::automations::held_elsewhere(&ctx, &[]).await, None);
    let undone = crate::app::putting_back::undo(
        &ctx,
        Some(ctx.stamp()),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;
    assert!(undone.is_err_and(|problem| problem.code == crate::error::codes::undo::CANNOT_SUCCEED));
    assert_eq!(watcher.holds(), [("films".to_owned(), true)]);
}

#[tokio::test]
async fn a_take_over_not_agreed_to_and_a_rehearsal_change_nothing_in_the_watcher() {
    let project = Scratch::new("keeping-unagreed");
    let watcher = Arc::new(Watched::with(vec![by_hand("7", true)]));
    let mut ctx = machine(&project, &watcher, None);
    let report = asked(&ctx, saving(Some(("7", "read")), false)).await;
    assert!(
        report.as_ref().is_ok_and(|report| matches!(
            report.filtered,
            Some(AnnounceFiltered::TakesOver { .. })
        )),
        "{report:?}"
    );
    ctx.dry_run = true;
    let report = asked(&ctx, save(Some(("7", "read")))).await;
    assert!(report.is_ok_and(|report| report.rehearsed));
    assert_eq!(watcher.holds(), [("by hand".to_owned(), true)]);
    assert!(watcher.told().is_empty());
}

#[tokio::test]
async fn a_filter_removed_while_the_watcher_cannot_be_asked_is_let_go_of_later() {
    let project = Scratch::new("keeping-unkeyed");
    let watcher = Arc::new(Watched::default());
    let ctx = machine(&project, &watcher, None);
    assert!(asked(&ctx, save(None)).await.is_ok());
    unkeyed(&ctx, WATCHER);
    let report = asked(&ctx, remove()).await;
    assert!(
        report.as_ref().is_ok_and(|report| matches!(
            &report.filtered,
            Some(AnnounceFiltered::Removed { handed_over: false, why: Some(why), .. })
                if why.contains("cannot be asked")
        )),
        "{report:?}"
    );
    assert_eq!(watcher.holds(), [("films".to_owned(), true)]);
}

#[tokio::test]
async fn a_plugin_that_declares_the_filters_and_does_not_serve_them_is_named() {
    let project = Scratch::new("keeping-unserved");
    let unknown = refused(lemonfiber_contract::wire::Kind::NotKnown);
    let ctx = machine(&project, &Arc::new(Watched::default()), None).with_http(Fake::by_path(
        vec![(path_of(ANNOUNCING, 1, "choices"), unknown)],
    ));
    assert_eq!(
        asked(&ctx, save(None)).await.err(),
        Some(seed::SERVICE_BEHIND)
    );
}
