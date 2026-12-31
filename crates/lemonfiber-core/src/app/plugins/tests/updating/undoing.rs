//! Undoing an update: the version before it back on with its data, and every reason it is
//! refused with nothing changed.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::{refused as engine_refused, spoke, Keyed, Recording, Reporting};

use super::super::{
    answering, document, installing, journalled, next, on, project_of, removing, source, updating,
    PINNED, PROVING, REPINNED,
};
use super::keeping::{handed, held, kept, machine, made, root, updated, EARLIER, KEEPING, NEWER};
use crate::app::plugins::aside;
use crate::app::plugins::tests::undo;
use crate::app::putting_back::Reversal;
use crate::app::{dispatch, Command, Ctx};
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Action, Kind};
use crate::model::{UndoneService, UndoneUpdate};
use crate::ports::docker::{Health, Lifecycle};
use crate::rollback::Reversal as Reversible;
use crate::test_support::media;

/// How often the engine is asked to put back what a service kept: once to unpack it and once
/// to read back what it unpacked.
pub(super) const PUTTING_BACK: usize = 2;
/// The id of the image the engine says the plugin runs.
pub(super) const RUNS: &str = "image-komga";

/// What stands between the household and the plugin.
const DOOR: &str = "door";

/// What an operator reads of a refusal.
pub(super) fn why(refused: Option<Box<Problem>>) -> String {
    refused
        .map(|one| format!("{} {} {:?}", one.code, one.meaning, one.detail))
        .unwrap_or_default()
}

/// The stamp of the last update on the record.
pub(super) fn last(ctx: &Ctx) -> Option<Instant> {
    journalled(ctx)
        .iter()
        .rev()
        .find(|change| matches!(change.kind, Kind::Updated { .. }))
        .map(|change| change.at)
}

/// A machine updated to 1.3.0 whose engine holds the image each version runs.
pub(super) async fn moved(name: &str) -> Ctx {
    let ctx = machine(name).await;
    assert_eq!(
        updated(&ctx, name).await.map(|one| one.install.recorded),
        Some(true)
    );
    let ids: Vec<(String, &str)> = [PINNED, REPINNED]
        .iter()
        .map(|digest| (format!("{}@{digest}", image(&ctx)), RUNS))
        .collect();
    let ids: Vec<(&str, &str)> = ids.iter().map(|(at, id)| (at.as_str(), *id)).collect();
    ctx.with_images(Pulled::identifying(&ids))
}

/// The image the plugin runs, without its digest.
pub(super) fn image(ctx: &Ctx) -> String {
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
        .map(|one| format!("{}: {}", one.target, one.because.why()))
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
    assert!(!made(&ctx).exists());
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
    assert!(said.contains("did not hold on it: answers: "), "{said}");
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
    let ctx = handed(moved("undone-stuck").await, Some(KEEPING));

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(said.contains("The next command tries again"), "{said}");
    assert!(said.contains("it stopped answering"), "{said}");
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

    unfetched.seams.runner = Keyed::answering(
        vec![(
            "pull",
            Err(crate::ports::process::Failure::NotFound {
                program: "docker".to_owned(),
            }),
        )],
        Ok(spoke("")),
    );
    let said = why(undo(&unfetched, at).await.err());
    assert!(said.contains("komga still runs 1.3.0"), "{said}");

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

    let about = root(&ctx).join("komga/about.json");
    assert!(std::fs::write(about, "{").is_ok());
    let said = why(undo(&ctx, last(&ctx)).await.err());
    assert!(said.contains("cannot be read"), "{said}");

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
pub(super) fn holding_accounts(ctx: Ctx) -> (Ctx, Arc<Recording>) {
    let about = root(&ctx).join("komga/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let holding = text.replace("\"provides\":[]", "\"provides\":[\"identity.source\"]");
    assert_ne!(holding, text);
    let tried = holding.replace("\"speaks\":[]", "\"speaks\":[\"identity.source@1.2\"]");
    assert_ne!(tried, holding);
    assert!(std::fs::write(&about, tried).is_ok());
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
        .map(|argv| {
            argv.iter()
                .any(|word| word.ends_with(".lemonfiber-closed.yml"))
        })
        .collect()
}

/// A media server answering as `now` while the project runs as it lies, and as `older` from
/// a start of the closed project until the next other one, `seen` having heard each.
pub(super) fn older_while_closed(
    seen: &Arc<Recording>,
    now: Arc<Fake>,
    older: Arc<Fake>,
) -> Arc<Fake> {
    let seen = Arc::clone(seen);
    Fake::handing(move |request| {
        let is_closed = starts(&seen).last() == Some(&true);
        let answering = Arc::clone(if is_closed { &older } else { &now });
        Box::pin(async move { crate::ports::http::Http::send(&*answering, &request).await })
    })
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

/// Somebody removed since is removed from the older data again, and the version before then
/// holds, with everybody else still in it.
#[tokio::test(start_paused = true)]
async fn an_undo_that_removes_somebody_again_goes_through() {
    let (mut ctx, seen) = holding_accounts(moved("undone-removed").await);
    media::moved_in(&ctx);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Healthy)
            .alongside(media::running()),
    );
    let mut ada = media::member("a7f3", "Ada", true);
    ada.access.administrator = true;
    let bea = media::member("b8e4", "Bea", true);
    let holding = |members: &[crate::ports::service::Member]| {
        let mut routes = media::household(members, &bea, &[]);
        routes.push(("/api/v1/libraries", vec![Answer::reply(200, "[]")]));
        Fake::by_path_in_turn(routes)
    };
    let now = holding(std::slice::from_ref(&ada));
    let http = older_while_closed(&seen, now, holding(&[ada.clone(), bea.clone()]));
    let ctx = ctx.with_http(http.clone());

    let undone = undo(&ctx, last(&ctx)).await;

    assert!(undone.is_ok(), "{:?}", undone.err());
    let sent = http.requests();
    assert_eq!(media::asked_about(&sent, "withdraw"), ["b8e4"]);
    assert_eq!(media::asked_about(&sent, "suspend"), Vec::<String>::new());
    assert_eq!(starts(&seen), vec![true, false]);
    let register = crate::app::plugins::read_or_empty(&ctx);
    let version = register.holds("komga").map(|one| one.version.as_str());
    assert_eq!(version, Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}

/// `ctx` with a door in front of the plugin, installed and running.
pub(super) fn behind_a_door(mut ctx: Ctx) -> Ctx {
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    let mut door = crate::test_support::an_installed(
        DOOR,
        vec![crate::test_support::a_placed(
            DOOR,
            &["stream.guard"],
            Some(8096),
        )],
    );
    door.forms = register
        .installed()
        .iter()
        .flat_map(|one| one.forms.clone())
        .collect();
    assert!(register.record(door).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["komga", DOOR],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx
}

/// Where turning it back does not get through either, the service that holds the accounts
/// stays stopped and so does the door before it, which is named first, with why and with
/// what starts it: that puts the newer version back first, and starts nothing while it
/// cannot.
#[tokio::test(start_paused = true)]
async fn an_undo_that_cannot_be_turned_back_keeps_the_household_out_until_it_is() {
    let (ctx, seen) = holding_accounts(behind_a_door(moved("undone-unturned").await));
    let ctx = handed(ctx, Some(KEEPING + PUTTING_BACK));

    let refused = undo(&ctx, last(&ctx)).await.err();

    let summary = refused.as_ref().map(|one| one.summary.clone());
    assert!(
        summary.is_some_and(|said| said.starts_with("The household cannot come in: door")),
        "{refused:?}"
    );
    let starting = refused
        .as_ref()
        .and_then(|one| one.remedies.first())
        .and_then(|one| one.detail.clone());
    assert_eq!(starting.as_deref(), Some("lemonfiber up --service door"));
    let said = why(refused);
    assert!(said.contains("could not be removed from it"), "{said}");
    assert!(said.contains("it stopped answering"), "{said}");
    assert!(said.contains("komga stays stopped"), "{said}");
    assert_eq!(starts(&seen), vec![true]);

    let start = || Command::Start {
        forms: Vec::new(),
        services: vec![DOOR.to_owned()],
    };
    let refused = dispatch(start(), &ctx).await.err();
    assert_eq!(
        refused.map(|one| one.code.to_string()).as_deref(),
        Some("UPDATE-7")
    );
    assert_eq!(starts(&seen), vec![true]);

    let ctx = handed(ctx, None);
    let started = dispatch(start(), &ctx).await;
    assert!(started.is_ok(), "{started:?}");
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    let register = crate::app::plugins::read_or_empty(&ctx);
    let version = register.holds("komga").map(|one| one.version.as_str());
    assert_eq!(version, Some("1.3.0"));
    let asked = seen.seen();
    let at = |service: &str| {
        asked.iter().rposition(|argv| {
            let said = |word: &str| argv.iter().any(|one| one == word);
            said("up") && said(service)
        })
    };
    assert!(at("komga").is_some() && at("komga") < at(DOOR), "{asked:?}");
}

/// An undo cut off while the door was stopped for it lets the household in again with the
/// next command, whether it had been recorded by then or not, and says where the door does
/// not start.
#[tokio::test(start_paused = true)]
async fn an_undo_cut_off_with_the_door_stopped_starts_it_again() {
    for (name, recorded) in [("undone-shut-early", false), ("undone-shut-late", true)] {
        let mut ctx = behind_a_door(moved(name).await);
        let at = root(&ctx);
        assert!(std::fs::rename(at.join("komga"), at.join("komga.coming")).is_ok());
        let about = at.join("komga.coming/about.json");
        let text = std::fs::read_to_string(&about).unwrap_or_default();
        let shut = text.replace("\"shut\":[]", "\"shut\":[\"door\"]");
        assert_ne!(shut, text);
        assert!(std::fs::write(&about, &shut).is_ok());
        if !recorded {
            let mut register = crate::app::plugins::read_or_empty(&ctx);
            let kept: Option<aside::Aside> = serde_json::from_str(&shut).ok();
            let earlier = kept.map(|one| one.was);
            register.forget("komga");
            assert!(earlier.is_some_and(|one| register.record(one).is_ok()));
            let kept = crate::app::plugins::kept_at(&ctx);
            assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
        }

        let seen = Arc::new(Recording::answering(Ok(spoke(""))));
        ctx.seams.runner = seen.clone();
        assert!(aside::mended(&ctx).await.is_ok());

        assert!(
            seen.seen().iter().any(|argv| {
                let said = |word: &str| argv.iter().any(|one| one == word);
                said("up") && said(DOOR)
            }),
            "{:?}",
            seen.seen()
        );
    }

    let mut ctx = behind_a_door(moved("undone-shut-stuck").await);
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    ctx.narrator = heard.clone();
    let at = root(&ctx);
    assert!(std::fs::rename(at.join("komga"), at.join("komga.coming")).is_ok());
    let about = at.join("komga.coming/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let shut = text.replace("\"shut\":[]", "\"shut\":[\"door\"]");
    assert!(std::fs::write(&about, shut).is_ok());
    ctx.seams.runner = Keyed::answering(vec![("up", Ok(engine_refused("no")))], Ok(spoke("")));
    assert!(aside::mended(&ctx).await.is_ok());
    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("door: it did not come up again")));
}

/// A machine that restarted while an undo held the door stopped lets the household in again at
/// its boot, with nobody there to ask it.
#[tokio::test(start_paused = true)]
async fn the_start_of_a_boot_starts_the_door_an_undo_had_stopped() {
    let mut ctx = behind_a_door(moved("undone-shut-boot").await);
    let at = root(&ctx);
    assert!(std::fs::rename(at.join("komga"), at.join("komga.coming")).is_ok());
    let about = at.join("komga.coming/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let shut = text.replace("\"shut\":[]", "\"shut\":[\"door\"]");
    assert_ne!(shut, text);
    assert!(std::fs::write(&about, shut).is_ok());
    let mut returning = crate::autostart::Returning::default().answering(true);
    returning.started(&["library".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);
    let seen = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = seen.clone();
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga", DOOR], Lifecycle::Running, Health::Healthy).waking_after(3),
    );

    let _ = dispatch(Command::AtBoot, &ctx).await;

    let first = seen
        .seen()
        .into_iter()
        .find(|argv| argv.iter().any(|word| word == "up"));
    assert!(
        first.is_some_and(|argv| argv.iter().any(|word| word == DOOR)),
        "{:?}",
        seen.seen()
    );
    assert_eq!(kept(&ctx), vec!["komga"]);
}

/// Where the version an undo took off cannot go back either, a boot starts the rest and leaves
/// what leads the household to it stopped.
#[tokio::test(start_paused = true)]
async fn the_start_of_a_boot_leaves_the_door_of_an_undo_that_is_stuck_stopped() {
    let mut ctx = handed(behind_a_door(moved("undone-shut-out").await), Some(0));
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    let at = root(&ctx);
    assert!(std::fs::rename(at.join("komga"), at.join("komga.coming")).is_ok());
    let about = at.join("komga.coming/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let shut = text.replace("\"shut\":[]", "\"shut\":[\"door\"]");
    assert_ne!(shut, text);
    assert!(std::fs::write(&about, &shut).is_ok());
    let kept: Option<aside::Aside> = serde_json::from_str(&shut).ok();
    register.forget("komga");
    assert!(kept.is_some_and(|one| register.record(one.was).is_ok()));
    let record = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(record.as_deref(), &register).is_ok());
    let mut returning = crate::autostart::Returning::default().answering(true);
    returning.started(&["library".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);
    let seen = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = seen.clone();
    crate::test_support::every_part_has_run(&ctx);
    let ran: Vec<&str> = lemonfiber_fixtures::stack::LIBRARY
        .into_iter()
        .chain(["komga", DOOR])
        .collect();
    let running = Reporting::holding(&ran, Lifecycle::Running, Health::Healthy);
    ctx.seams.engine = Arc::new(running);

    let booted = dispatch(Command::AtBoot, &ctx).await;

    assert!(booted.is_ok(), "{booted:?}");
    let ups: Vec<Vec<String>> = seen
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "up"))
        .collect();
    assert!(!ups.is_empty());
    let started = |service: &str| ups.iter().flatten().any(|word| word == service);
    assert!(!started(DOOR) && !started("komga"), "{ups:?}");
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

/// What describes the version `ctx` keeps, with `change` made to it.
pub(super) fn describing(ctx: &Ctx, change: impl FnOnce(&mut serde_json::Value)) {
    let about = root(ctx).join("komga/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let mut aside = serde_json::from_str(&text).unwrap_or_default();
    change(&mut aside);
    assert!(std::fs::write(&about, aside.to_string()).is_ok());
}

/// `ctx` whose version kept held a value of the plugin's secret `token`, which `also` says
/// more of, and another than is held now.
fn holding_a_token(ctx: &Ctx, also: &str) {
    let secret = format!(r#"{{"id":"token","of":"komga","why":"signing in"{also}}}"#);
    let secret: serde_json::Value = serde_json::from_str(&secret).unwrap_or_default();
    let name = crate::settings::named("komga", "token");
    describing(ctx, |aside| {
        if let Some(secrets) = aside.pointer_mut("/was/declared/secrets") {
            *secrets = serde_json::Value::Array(vec![secret]);
        }
        if let Some(held) = aside.pointer_mut("/credentials") {
            *held = serde_json::json!({ name: "older" });
        }
    });
}

/// A credential the operator can put back is asked for before the undo; a value the service
/// gave is not, and is named with what to do; a code that claimed it is spent.
#[tokio::test]
async fn an_undo_waits_for_no_credential_that_nobody_can_put_back() {
    let ctx = moved("undone-token").await;
    holding_a_token(&ctx, "");
    let said = why(undo(&ctx, last(&ctx)).await.err());
    assert!(said.contains("was replaced after the update"), "{said}");

    for (name, also, told) in [
        ("undone-captured", r#","captured":true"#, true),
        ("undone-code", r#","lapses_s":240"#, false),
    ] {
        let ctx = moved(name).await;
        holding_a_token(&ctx, also);
        let undone = undo(&ctx, last(&ctx)).await;
        let said = undone.as_ref().map(noted).unwrap_or_default();
        assert!(undone.is_ok(), "{:?}", undone.err());
        assert_eq!(
            said.contains("revoked where it was given out"),
            told,
            "{said}"
        );
    }
}

/// Where a host outside holds the accounts, nobody is asked after or kept out, no removal is
/// noted, and the undo says where they are.
#[tokio::test(start_paused = true)]
async fn an_undo_keeps_nobody_out_whose_accounts_are_held_elsewhere() {
    let mut ctx = moved("undone-elsewhere").await;
    describing(&ctx, |aside| {
        if let Some(provides) = aside.pointer_mut("/was/services/0/provides") {
            *provides = serde_json::json!(["identity.source"]);
        }
        let placed = aside.pointer_mut("/was/services/0");
        if let Some(placed) = placed.and_then(serde_json::Value::as_object_mut) {
            let fields = placed.entry("fields").or_insert(serde_json::json!({}));
            if let Some(fields) = fields.as_object_mut() {
                fields.insert("accounts_at".to_owned(), "accounts.example".into());
            }
        }
    });
    aside::withdrawn(&ctx, "b8e4");
    let seen = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = seen.clone();

    let undone = undo(&ctx, last(&ctx)).await;

    let said = undone.as_ref().map(noted).unwrap_or_default();
    assert!(
        said.contains("held at accounts.example"),
        "{said} {:?}",
        undone.err()
    );
    assert_eq!(starts(&seen), vec![false]);
}

/// Where the version that comes back offers no way to tell who has a password, the rehearsal says
/// that everybody is switched off, before anything is.
#[tokio::test]
async fn an_undo_that_would_switch_everybody_off_says_so_before_it() {
    let ctx = moved("undone-untried").await;
    describing(&ctx, |aside| {
        if let Some(provides) = aside.pointer_mut("/was/services/0/provides") {
            *provides = serde_json::json!(["identity.source"]);
        }
    });

    let would = undo(&ctx.clone().rehearsing(), last(&ctx)).await;

    let said = would.as_ref().map(noted).unwrap_or_default();
    assert!(
        said.contains("every account that comes back is switched off")
            && said.contains("lemonfiber reissue"),
        "{said} {:?}",
        would.err()
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
}

/// Everything that stops for an undo, the door before the plugin among it, and that accounts are
/// switched off, is said by its rehearsal and by the act before anything stops.
#[tokio::test(start_paused = true)]
async fn everything_an_undo_stops_is_said_before_it_does() {
    let (mut ctx, seen) = holding_accounts(behind_a_door(moved("undone-foretold").await));
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    ctx.narrator = heard.clone();
    let stopping = [
        "komga: stopped until 1.2.0 is on",
        "door: stopped until nobody who must stay out is left",
        "accounts in komga are switched off",
    ];
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    let would = undo(&rehearsing, last(&ctx)).await;

    let said = would.as_ref().map(noted).unwrap_or_default();
    assert!(stopping.iter().all(|one| said.contains(one)), "{would:?}");
    assert!(!seen.ran("stop") && !seen.ran("rm") && !seen.ran("up"));

    let _ = undo(&ctx, last(&ctx)).await;

    let said = heard.said();
    let before = said
        .iter()
        .find(|one| one.starts_with("putting komga back"));
    assert!(
        before.is_some_and(|line| stopping.iter().all(|one| line.contains(one))),
        "{said:?}"
    );
}
