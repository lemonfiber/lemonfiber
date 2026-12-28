//! Undoing an update: the version before it back on with its data, and every reason it is
//! refused with nothing changed.

use std::sync::Arc;

use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::{refused as engine_refused, spoke, Keyed, Recording, Reporting};

use super::super::{
    answering, document, installing, journalled, next, on, project_of, removing, source, updating,
    PINNED, PROVING, REPINNED,
};
use super::keeping::{held, kept, machine, root, updated, EARLIER, NEWER};
use crate::app::plugins::aside;
use crate::app::putting_back::{undo, Reversal};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Action, Kind};
use crate::model::{UndoneService, UndoneUpdate};
use crate::rollback::Reversal as Reversible;

/// What an operator reads of a refusal.
fn why(refused: Option<Box<Problem>>) -> String {
    refused
        .map(|one| format!("{} {} {:?}", one.code, one.meaning, one.detail))
        .unwrap_or_default()
}

/// The stamp of the last update on the record.
fn last(ctx: &Ctx) -> Option<Instant> {
    journalled(ctx)
        .iter()
        .rev()
        .find(|change| matches!(change.kind, Kind::Updated { .. }))
        .map(|change| change.at)
}

/// A machine updated to 1.3.0 whose engine holds the image each version runs.
async fn moved(name: &str) -> Ctx {
    let ctx = machine(name).await;
    assert_eq!(
        updated(&ctx, name).await.map(|one| one.install.recorded),
        Some(true)
    );
    let ids: Vec<(String, &str)> = [PINNED, REPINNED]
        .iter()
        .map(|digest| (format!("{}@{digest}", image(&ctx)), "id"))
        .collect();
    let ids: Vec<(&str, &str)> = ids.iter().map(|(at, id)| (at.as_str(), *id)).collect();
    ctx.with_images(Pulled::identifying(&ids))
}

/// The image the plugin runs, without its digest.
fn image(ctx: &Ctx) -> String {
    crate::app::plugins::read_or_empty(ctx)
        .installed()
        .iter()
        .flat_map(|one| &one.services)
        .map(|placed| placed.image.clone())
        .next()
        .unwrap_or_default()
}

/// What undoing the update stamped `at` does with what the plugin keeps.
fn put_back(at: Instant) -> UndoneUpdate {
    UndoneUpdate {
        plugin: "komga".to_owned(),
        from: "1.3.0".to_owned(),
        to: "1.2.0".to_owned(),
        services: vec![UndoneService {
            service: "komga".to_owned(),
            goes_back_to: Some(at),
            accounts: false,
        }],
    }
}

/// What the history says of the last update: how far it goes back, what undoing it does, and
/// why it goes no further.
fn told(ctx: &Ctx) -> Option<(Option<Reversible>, Option<UndoneUpdate>, String)> {
    let report = crate::app::history::history(ctx).ok()?;
    let at = last(ctx)?;
    let row = report
        .changes
        .into_iter()
        .find(|one| one.at == at && one.did.starts_with("moved from"))?;
    Some((
        Some(row.reversal),
        row.update,
        row.because.unwrap_or_default(),
    ))
}

/// Each sentence `reversal` says beyond what went back.
fn noted(reversal: &Reversal) -> String {
    reversal
        .noted
        .iter()
        .map(|one| format!("{}: {}", one.target, one.because))
        .collect::<Vec<_>>()
        .join("; ")
}

#[tokio::test]
async fn an_undone_update_brings_the_earlier_version_back_with_its_data_and_can_be_undone() {
    let ctx = moved("undone-back").await;
    let first = last(&ctx);

    let back = undo(&ctx, first).await;

    let back = back.unwrap_or_default();
    assert_eq!(
        back.reversed
            .iter()
            .map(|undo| undo.action.clone())
            .collect::<Vec<_>>(),
        vec![Action::Repin {
            previous: "1.2.0".to_owned(),
            current: "1.3.0".to_owned(),
        }]
    );
    assert_eq!(back.update, first.map(put_back));
    assert!(noted(&back).contains("seed"), "{back:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(document(&ctx).contains(PINNED) && !document(&ctx).contains(REPINNED));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(kept(&ctx), vec!["komga"]);

    assert!(std::fs::write(super::keeping::database(&ctx), "read again by 1.2.0").is_ok());
    let second = last(&ctx);
    assert!(second > first);
    assert!(undo(&ctx, second).await.is_ok());
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}

#[tokio::test]
async fn a_rehearsed_undo_says_what_becomes_of_the_data_and_the_history_does_too() {
    let mut ctx = moved("undone-rehearsed").await;
    ctx.dry_run = true;

    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();

    assert!(back.rehearsed);
    assert_eq!(back.update, last(&ctx).map(put_back));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    let (reversal, update, because) = told(&ctx).unwrap_or_default();
    assert_eq!(reversal, Some(Reversible::Partial));
    assert_eq!(update, back.update);
    assert!(because.contains("just before the update"), "{because}");
}

/// The history offers an update to be undone while the version before it is kept, and not
/// once the days the operator keeps one for have passed.
#[tokio::test]
async fn the_history_offers_an_undo_only_while_the_earlier_version_is_kept() {
    let mut ctx = moved("undone-told").await;
    crate::test_support::settings_recorded(&ctx, &[("LEMONFIBER_PLUGIN_UNDO_DAYS", "3")]);
    let kept = told(&ctx).unwrap_or_default();
    assert_eq!(kept.0, Some(Reversible::Partial));
    assert!(kept.1.is_some());

    let later = ctx.stamp().later(4 * crate::instant::DAY);
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::at(later.seconds());
    let gone = told(&ctx).unwrap_or_default();
    assert_eq!((gone.0, gone.1), (Some(Reversible::None), None));
    assert!(undo(&ctx, last(&ctx)).await.is_err());
}

#[tokio::test]
async fn an_earlier_version_that_does_not_hold_gives_way_to_the_one_it_was_to_replace() {
    let mut ctx = moved("undone-unproved").await.with_http(answering(503));

    let said = why(undo(&ctx, last(&ctx)).await.err());
    assert!(said.contains("UNDO-3"), "{said}");
    assert!(
        said.contains("komga 1.3.0 is on again, with its data"),
        "{said}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), vec!["komga"]);

    ctx.seams.runner = Keyed::answering(vec![("up", Ok(engine_refused("no")))], Ok(spoke("")));
    let said = why(undo(&ctx, last(&ctx)).await.err());
    assert!(said.contains("its containers are not running"), "{said}");
}

#[tokio::test]
async fn an_undo_whose_data_cannot_go_back_says_the_next_command_tries_again() {
    let ctx = moved("undone-stuck").await;
    let mut vault = crate::app::fixtures::FakeArchive::carrying();
    vault.extract = Err(crate::archive::Fault::new("the disk is full"));
    let ctx = ctx.with_archives(crate::app::fixtures::archiving(&Arc::new(vault)));

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(said.contains("The next command tries again"), "{said}");
    assert!(said.contains("the disk is full"), "{said}");
}

#[tokio::test]
async fn an_undo_is_refused_with_nothing_changed_where_the_earlier_version_cannot_come_back() {
    let ctx = moved("undone-refused").await;
    let at = last(&ctx);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));

    let mut absent = ctx.clone();
    absent.seams.runner = runner.clone();
    absent.seams.engine = Arc::new(Reporting::absent());
    assert!(why(undo(&absent, at).await.err()).contains("What runs could not be read"));

    let mut gone = ctx.clone().with_images(Pulled::holding(Vec::new()));
    gone.seams.runner = runner.clone();
    gone.settings.reaching = crate::config::Reaching::without(crate::config::REACH_REGISTRY_KEY);
    let said = why(undo(&gone, at).await.err());
    assert!(said.contains("is not on this machine any more"), "{said}");

    let mut unread = ctx.clone().with_images(Pulled::unreachable("no engine"));
    unread.seams.runner = runner.clone();
    assert!(why(undo(&unread, at).await.err()).contains("no engine"));

    let mut unfetched = ctx.clone().with_images(Pulled::holding(Vec::new()));
    unfetched.seams.runner = Keyed::answering(
        vec![("pull", Ok(engine_refused("no such manifest")))],
        Ok(spoke("")),
    );
    let said = why(undo(&unfetched, at).await.err());
    assert!(said.contains("no such manifest"), "{said}");

    let shipped = root(&ctx).join("komga/shipped/plugin.toml");
    let was = std::fs::read_to_string(&shipped).unwrap_or_default();
    assert!(std::fs::write(&shipped, format!("{was}\n# changed")).is_ok());
    let said = why(undo(&ctx, at).await.err());
    assert!(said.contains("is not what was installed"), "{said}");
    assert!(std::fs::write(&shipped, was).is_ok());

    let project = std::fs::read_to_string(project_of(&ctx)).unwrap_or_default();
    assert!(std::fs::write(project_of(&ctx), format!("{project}\n# by hand")).is_ok());
    assert!(undo(&ctx, at).await.is_err());
    assert!(std::fs::write(project_of(&ctx), project).is_ok());

    assert!(!runner.ran("rm") && !runner.ran("up"));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}

#[tokio::test]
async fn an_image_no_longer_here_is_fetched_by_its_digest_before_anything_stops() {
    let mut ctx = moved("undone-fetched")
        .await
        .with_images(Pulled::holding(Vec::new()));
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();

    assert!(undo(&ctx, last(&ctx)).await.is_ok());

    let asked: Vec<String> = runner.seen().iter().map(|argv| argv.join(" ")).collect();
    let at = |word: &str| asked.iter().position(|one| one.contains(word));
    let fetched = format!("pull {}@{PINNED}", image(&ctx));
    assert!(
        at(&fetched).is_some() && at(&fetched) < at(" rm "),
        "{asked:?}"
    );
}

#[tokio::test]
async fn an_update_with_no_earlier_version_kept_cannot_be_undone() {
    let ctx = moved("undone-unkept").await;
    let first = last(&ctx);
    let third = next().replace("1.3.0", "1.4.0");
    assert!(updating(&ctx, &source("undone-unkept-third", &third))
        .await
        .is_ok());
    let said = why(undo(&ctx, first).await.err());
    assert!(said.contains("a later update of it stands"), "{said}");

    assert!(std::fs::remove_dir_all(root(&ctx).join("komga")).is_ok());
    assert!(why(undo(&ctx, last(&ctx)).await.err()).contains("is not kept"));

    let at = last(&ctx);
    assert!(removing(&ctx, "komga").await.is_ok());
    assert!(why(undo(&ctx, at).await.err()).contains("is not installed any more"));
    assert!(installing(&ctx, &source("undone-unkept-again", PROVING))
        .await
        .is_ok());
    assert!(undo(&ctx, at).await.is_err());
}

/// `ctx` whose version kept holds the household's accounts, with somebody removed since, and
/// what remembers each command its engine is given.
fn holding_accounts(ctx: Ctx) -> (Ctx, Arc<Recording>) {
    let about = root(&ctx).join("komga/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let holding = text.replace("\"provides\":[]", "\"provides\":[\"identity.source\"]");
    assert_ne!(holding, text);
    assert!(std::fs::write(&about, holding).is_ok());
    aside::withdrawn(&ctx, "b8e4");
    let seen = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = ctx;
    ctx.seams.runner = seen.clone();
    (ctx, seen)
}

/// Every start `runner` was asked for, and whether each was from the closed project.
fn starts(runner: &Recording) -> Vec<bool> {
    runner
        .seen()
        .iter()
        .filter(|argv| argv.iter().any(|word| word == "up"))
        .map(|argv| argv.iter().any(|word| word.ends_with("closed.yml")))
        .collect()
}

/// Nobody answers for the accounts, so the undo goes back to the newer version, which is
/// the only one the household can reach.
#[tokio::test(start_paused = true)]
async fn an_undo_that_cannot_remove_somebody_again_is_turned_back() {
    let (ctx, seen) = holding_accounts(moved("undone-unremoved").await);

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(said.contains("could not be removed from it"), "{said}");
    assert!(
        said.contains("komga 1.3.0 is on again, with its data"),
        "{said}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(starts(&seen), vec![true, false]);
}

/// Where turning it back does not get through either, the service that holds the accounts
/// stays stopped, and is named with why.
#[tokio::test(start_paused = true)]
async fn an_undo_that_cannot_be_turned_back_leaves_the_accounts_stopped_and_named() {
    let (ctx, seen) = holding_accounts(moved("undone-unturned").await);
    let mut vault = crate::app::fixtures::FakeArchive::carrying();
    vault.extract = Err(crate::archive::Fault::new("the disk is full"));
    vault.unpacks = 1;
    let ctx = ctx.with_archives(crate::app::fixtures::archiving(&Arc::new(vault)));

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(said.contains("could not be removed from it"), "{said}");
    assert!(said.contains("the disk is full"), "{said}");
    assert!(said.contains("komga stays stopped"), "{said}");
    assert!(said.contains("The next command tries again"), "{said}");
    assert_eq!(starts(&seen), vec![true]);
    assert!(seen.ran("rm"));
}

/// Somebody removed from the household is noted in the version kept that holds its
/// accounts, and in no other.
#[tokio::test]
async fn a_member_removed_since_is_noted_with_the_data_that_would_bring_them_back() {
    let ctx = moved("undone-member").await;
    let at = last(&ctx);
    assert!(std::fs::create_dir_all(root(&ctx).join("empty")).is_ok());
    let gone = || {
        at.and_then(|at| aside::earlier(&ctx, "komga", at))
            .map(|(aside, _)| aside.withdrawn)
    };
    aside::withdrawn(&ctx, "b8e4");
    assert_eq!(gone(), Some(Vec::new()));

    let about = root(&ctx).join("komga/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let holding = text.replace("\"provides\":[]", "\"provides\":[\"identity.source\"]");
    assert_ne!(holding, text);
    assert!(std::fs::write(&about, holding).is_ok());
    aside::withdrawn(&ctx, "b8e4");
    assert_eq!(gone(), Some(vec!["b8e4".to_owned()]));
    let told = crate::app::history::history(&ctx).map(|one| crate::test_support::json(&one));
    assert!(told.is_ok_and(|text| text.contains("accounts, passwords and limits")));
}
