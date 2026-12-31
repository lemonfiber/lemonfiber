//! A start of a form holding a part this build carries that this machine has never run:
//! its install offered, offline, and nothing of the form written or started without the
//! yes to it.

use super::embedding::ran;
use super::fetching::Serving;
use super::*;
use crate::app::{Command, InstallsAgreed, Outcome};
use crate::model::LifecycleReport;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::Reporting;

/// The part offered.
const PART: &str = "jellyfin";

/// Its adapter.
const ADAPTER: &str = "jellyfin-adapter";

/// The form holding it.
fn library() -> Vec<String> {
    vec!["library".to_owned()]
}

/// A runner answering git as an install's source does, recording everything run.
pub(super) fn watching() -> Arc<Serving> {
    refusing(None)
}

/// The same, refusing `verb` once something has been removed, where one is named.
pub(super) fn refusing(verb: Option<&'static str>) -> Arc<Serving> {
    Arc::new(Serving::listing("", MANIFEST).refusing_after_removal(verb))
}

/// Whether anything was brought up.
fn started(serving: &Serving) -> bool {
    serving
        .ran()
        .iter()
        .any(|argv| argv.iter().any(|word| word == "up" || word == "start"))
}

/// A machine that has run every part the bundle installs but [`PART`], whose engine holds
/// no container for it, with its server and adapter answering every proof its install
/// asks.
fn fresh(name: &str, serving: &Arc<Serving>) -> Ctx {
    let mut ctx = super::embedding::unmoved(name, serving);
    ctx.seams.runner = serving.clone();
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[ADAPTER], Lifecycle::Running, Health::Healthy).publishing(&[(
            ADAPTER,
            "127.0.0.1",
            8080,
        )]),
    );
    let _ = std::fs::remove_dir_all(crate::plugin::configuration(&stack_of(&ctx), PART));
    ctx
}

/// What an up of the library form, answering `offer`, came to.
async fn up(
    ctx: &Ctx,
    offer: Option<InstallsAgreed>,
) -> Result<LifecycleReport, Box<crate::error::Problem>> {
    let up = Command::Up {
        forms: library(),
        offer,
    };
    match crate::app::dispatch(up, ctx).await? {
        Outcome::Lifecycle(report) => Ok(*report),
        other => unreachable!("an up answers with its lifecycle report, not {other:?}"),
    }
}

/// The yes a start's report asks for: its offer, with every approval its installs list.
fn yes(report: LifecycleReport) -> Option<InstallsAgreed> {
    let approved = report
        .installing
        .iter()
        .flat_map(|one| one.approvals.clone())
        .collect();
    report.offer.map(|offer| InstallsAgreed { offer, approved })
}

/// Whether a start went past the install it offered: it ran, whatever its services then
/// came to, rather than answering with the install still on offer.
fn no_offer(report: &Result<LifecycleReport, Box<crate::error::Problem>>) -> bool {
    match report {
        Ok(one) => one.installing.is_empty(),
        Err(problem) => problem.code == crate::error::codes::life::NEVER_SETTLED,
    }
}

/// An up answering nothing offers the install, names it, and writes and starts nothing.
#[tokio::test]
async fn an_up_of_a_part_never_run_here_offers_its_install_and_starts_nothing() {
    let serving = watching();
    let ctx = fresh("offline-offered", &serving);

    let report = up(&ctx, None).await;

    let report = report.ok();
    assert_eq!(
        report.as_ref().map(|one| one
            .installing
            .iter()
            .map(|install| (install.plugin.as_str(), install.offer.is_some()))
            .collect::<Vec<_>>()),
        Some(vec![(PART, true)])
    );
    assert!(report
        .as_ref()
        .is_some_and(|one| one.offer.is_some() && one.command.is_empty() && !one.rehearsed));
    assert!(!started(&serving));
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// A rehearsal names the install on offer beside what the start would run, and installs
/// nothing.
#[tokio::test]
async fn a_rehearsed_up_names_the_install_and_installs_nothing() {
    let serving = watching();
    let mut ctx = fresh("offline-rehearsed", &serving);
    ctx.dry_run = true;

    let report = up(&ctx, None).await.ok();

    assert!(report.as_ref().is_some_and(|one| one.rehearsed
        && !one.command.is_empty()
        && one.offer.is_some()
        && one.installing.iter().any(|install| install.plugin == PART)));
    assert!(!started(&serving));
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// An up answering the offer standing now installs the part from this build and then
/// starts the form, with nothing left on offer.
#[tokio::test]
async fn an_up_answering_the_offer_installs_the_part_and_starts() {
    let serving = watching();
    let ctx = fresh("offline-answered", &serving);
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let report = up(&ctx, offer).await;

    assert!(no_offer(&report), "{report:?}");
    assert!(started(&serving));
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

/// An up answering an offer that is not the one standing now is refused, and installs,
/// writes and starts nothing.
#[tokio::test]
async fn an_up_answering_a_moved_offer_is_refused() {
    let serving = watching();
    let ctx = fresh("offline-moved", &serving);

    let refused = up(&ctx, Some(InstallsAgreed::to("not-the-offer".to_owned()))).await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::life::OFFLINE_INSTALL_MOVED)
    );
    assert!(!started(&serving));
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// A part whose stack service has run here is a move in place rather than an install,
/// so an up offers no install and starts as it always has.
#[tokio::test]
async fn a_part_that_has_run_here_is_offered_a_move_and_no_install() {
    let serving = watching();
    let ctx = fresh("offline-ran", &serving);
    ran(&stack_of(&ctx), PART);
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    let rehearsed = up(&rehearsing, None).await;
    let real = up(&ctx, None).await;

    assert!(
        rehearsed.as_ref().is_ok_and(|one| one.installing.is_empty()
            && one.offer.is_none()
            && one.moves.iter().any(|offered| offered.plugin == PART)),
        "{rehearsed:?}"
    );
    assert!(no_offer(&real) && started(&serving), "{real:?}");
}

/// A streamed start answering no install it offers is refused before anything runs.
#[tokio::test]
async fn a_streamed_start_answering_nothing_is_refused() {
    let serving = watching();
    let ctx = fresh("offline-streamed", &serving);

    let opened = crate::app::start_progress(&ctx, &library(), &[], None).await;

    assert_eq!(
        opened.err().map(|problem| problem.code),
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNANSWERED)
    );
    assert!(!started(&serving));
}

/// Whether the whole form was brought up: a start naming no service, as a start of
/// forms is, rather than one naming a plugin's own.
fn brought_the_form_up(serving: &Serving) -> bool {
    serving
        .ran()
        .iter()
        .any(|argv| argv.iter().any(|word| word == "up") && !argv.iter().any(|word| word == "--"))
}

/// An install agreed to whose proofs do not hold is put back, and stops the start: the
/// part is not recorded and nothing of the form is started.
#[tokio::test]
async fn an_install_that_does_not_hold_stops_the_start() {
    let serving = watching();
    let ctx =
        fresh("offline-unheld", &serving).with_http(lemonfiber_fixtures::http::Fake::silent());
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let refused = up(&ctx, offer).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNHELD)
    );
    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.summary.contains(PART)
                && problem
                    .remedies
                    .iter()
                    .any(|remedy| remedy.action.contains("lemonfiber plugin install jellyfin"))),
        "{refused:?}"
    );
    assert!(!brought_the_form_up(&serving));
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// An install a start offered over a stack already running that is put back starts no
/// stack service in the part's place, so the part has still not run here and the next
/// start offers its install again rather than a move.
#[tokio::test]
async fn an_install_put_back_over_a_running_stack_is_offered_again() {
    let serving = watching();
    let mut ctx =
        fresh("offline-put-back", &serving).with_http(lemonfiber_fixtures::http::Fake::silent());
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[ADAPTER, "navidrome"], Lifecycle::Running, Health::Healthy)
            .publishing(&[(ADAPTER, "127.0.0.1", 8080)]),
    );
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let refused = up(&ctx, offer).await.err();
    let again = up(&ctx, None).await.ok();

    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNHELD)
    );
    let asked = serving.ran();
    assert!(
        !asked.iter().any(|argv| argv.iter().any(|word| word == "up")
            && argv.last().map(String::as_str) == Some(PART)),
        "{asked:?}"
    );
    assert!(
        again.as_ref().is_some_and(|one| one
            .installing
            .iter()
            .any(|install| install.plugin == PART)
            && !one.moves.iter().any(|offered| offered.plugin == PART)),
        "{again:?}"
    );
}

/// A start offering the install over `ctx`, then answering it, came to.
async fn answered(ctx: &Ctx) -> Option<crate::error::Code> {
    let offer = up(ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());
    up(ctx, offer).await.err().map(|problem| problem.code)
}

/// A context whose part's own container fills its configuration directory when it
/// starts, and whose proofs then do not hold.
fn filled(name: &str) -> Ctx {
    let mut ctx = fresh(name, &watching()).with_http(lemonfiber_fixtures::http::Fake::silent());
    let config = crate::plugin::configuration(&stack_of(&ctx), PART);
    ctx.seams.runner = Arc::new(Serving::listing("", MANIFEST).filling(config));
    ctx
}

/// An install whose own container wrote into the configuration directory the run made
/// for it is put back with that directory gone, named in what went back, so the next
/// start offers the install again rather than a move.
#[tokio::test]
async fn a_directory_a_failed_install_filled_goes_with_it_and_the_install_is_offered_again() {
    let ctx = filled("offline-filled");
    let config = crate::plugin::configuration(&stack_of(&ctx), PART);

    let refused = answered(&ctx).await;
    let again = up(&ctx, None).await.ok();

    assert_eq!(
        refused,
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNHELD)
    );
    assert!(!config.exists(), "{config:?}");
    assert!(
        again.as_ref().is_some_and(|one| one
            .installing
            .iter()
            .any(|install| install.plugin == PART)
            && !one.moves.iter().any(|offered| offered.plugin == PART)),
        "{again:?}"
    );
}

/// A directory that was there before the install is left with what it holds when the
/// install is put back.
#[tokio::test]
async fn a_directory_there_before_a_failed_install_is_left_with_what_it_holds() {
    let ctx = filled("offline-there-before");
    let before = crate::plugin::configuration(&stack_of(&ctx), ADAPTER);
    assert!(std::fs::create_dir_all(&before).is_ok());
    assert!(std::fs::write(before.join("kept.json"), "{}").is_ok());

    let refused = answered(&ctx).await;

    assert_eq!(
        refused,
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNHELD)
    );
    assert_eq!(
        std::fs::read_to_string(before.join("kept.json")).ok(),
        Some("{}".to_owned())
    );
}

/// A streamed start answering the offer standing now installs the part from this build
/// and then streams the start of the form.
#[tokio::test]
async fn a_streamed_start_answering_the_offer_installs_and_starts() {
    let serving = watching();
    let ctx = fresh("offline-streamed-answered", &serving);
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let opened = crate::app::start_progress(&ctx, &library(), &[], offer.as_ref()).await;

    assert!(opened.is_ok(), "{:?}", opened.err());
    assert_eq!(counted(reading(&ctx).await), Some(1));
    assert!(brought_the_form_up(&serving));
}

/// A streamed start that is rehearsed installs nothing.
#[tokio::test]
async fn a_rehearsed_streamed_start_installs_nothing() {
    let serving = watching();
    let ctx = fresh("offline-streamed-rehearsed", &serving);
    let rehearsing = ctx.clone().rehearsing();

    let opened = crate::app::start_progress(&rehearsing, &library(), &[], None).await;

    assert!(opened.is_ok(), "{:?}", opened.err());
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// A streamed start of named services offers no install and answers none: it installs
/// nothing and starts what it names.
#[tokio::test]
async fn a_streamed_start_of_named_services_installs_nothing() {
    let serving = watching();
    let ctx = fresh("offline-streamed-named", &serving);

    let opened =
        crate::app::start_progress(&ctx, &library(), &["navidrome".to_owned()], None).await;

    assert!(opened.is_ok(), "{:?}", opened.err());
    assert_eq!(counted(reading(&ctx).await), Some(0));
    assert!(serving.ran().iter().any(|argv| {
        argv.iter().any(|word| word == "up") && argv.iter().any(|word| word == "navidrome")
    }));
}

/// Puts something in the way of every install's tree, so none can be read.
fn unreadable(ctx: &Ctx) {
    let data = crate::app::targets::layout(ctx).map(|paths| paths.data_dir().to_path_buf());
    let _ = data.map(|data| {
        let _ = std::fs::create_dir_all(&data);
        std::fs::write(data.join("checkouts"), "in the way")
    });
}

/// A start whose install could not be read says why, offers no yes, and refuses one.
#[tokio::test]
async fn an_up_whose_install_could_not_be_read_offers_no_yes_and_says_why() {
    let serving = watching();
    let ctx = fresh("offline-no-yes", &serving);
    unreadable(&ctx);

    let unanswered = up(&ctx, None).await.ok();
    assert_eq!(
        unanswered.as_ref().map(|report| report.offer.clone()),
        Some(None)
    );
    assert!(
        unanswered.is_some_and(|report| !report.installing.is_empty()
            && report.installing.iter().all(|one| one.why.is_some()))
    );

    let rehearsed = up(&ctx.clone().rehearsing(), None).await.ok();
    assert_eq!(
        rehearsed.as_ref().map(|report| report.offer.clone()),
        Some(None)
    );
    assert!(rehearsed.is_some_and(|report| report.installing.iter().all(|one| one.why.is_some())));

    let refused = up(&ctx, Some(InstallsAgreed::to("any-offer".to_owned())))
        .await
        .err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNREAD)
    );
    assert!(refused.is_some_and(|problem| problem.meaning.contains(PART)));
    assert!(!started(&serving));
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// A switch and a streamed start hold an install that could not be read as an up does.
#[tokio::test]
async fn a_switch_and_a_streamed_start_refuse_a_yes_no_offer_stands_for() {
    let serving = watching();
    let ctx = fresh("offline-no-yes-either", &serving);
    unreadable(&ctx);

    let unanswered = switch(&ctx, None).await.ok();
    assert_eq!(unanswered.map(|report| report.offer), Some(None));
    let refused = switch(&ctx, Some(InstallsAgreed::to("any-offer".to_owned())))
        .await
        .err();
    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNREAD)
    );

    let opened = crate::app::start_progress(&ctx, &library(), &[], None).await;
    assert_eq!(
        opened.err().map(|problem| problem.code),
        Some(crate::error::codes::life::OFFLINE_INSTALL_UNREAD)
    );
    assert!(!started(&serving));
}

/// Nothing is offered where the record of what is installed cannot be read, and an
/// install whose reading cannot be made is offered with why.
#[tokio::test]
async fn an_unread_record_offers_nothing_and_an_unread_install_says_why() {
    let serving = watching();
    let ctx = fresh("offline-unread", &serving);
    unreadable(&ctx);

    let unread = crate::app::offline(&ctx, &library()).await;

    assert!(
        unread.is_ok_and(|offline| offline.is_some_and(|offline| offline
            .installs
            .iter()
            .all(|install| install.offer.is_none() && install.why.is_some())))
    );

    let record = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(record, "{ not json").is_ok());
    let offline = crate::app::offline(&ctx, &library()).await;
    assert!(offline.is_ok_and(|offline| offline.is_none()));
}

/// What a switch to the library form, answering `offer`, came to.
async fn switch(
    ctx: &Ctx,
    offer: Option<InstallsAgreed>,
) -> Result<LifecycleReport, Box<crate::error::Problem>> {
    let switch = Command::Switch {
        forms: library(),
        offer,
    };
    match crate::app::dispatch(switch, ctx).await? {
        Outcome::Lifecycle(report) => Ok(*report),
        other => unreachable!("a switch answers with its lifecycle report, not {other:?}"),
    }
}

/// A switch is a start too: answering nothing, it offers the install and stops, writes
/// and starts nothing; rehearsed, it names the install; answering the offer, it installs
/// the part and switches.
#[tokio::test]
async fn a_switch_offers_the_install_as_an_up_does() {
    let serving = watching();
    let ctx = fresh("offline-switch", &serving);

    let unanswered = switch(&ctx, None).await.ok();
    assert!(unanswered
        .as_ref()
        .is_some_and(|one| one.command.is_empty()
            && one.installing.iter().any(|install| install.plugin == PART)));
    assert!(!started(&serving));

    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;
    let rehearsed = switch(&rehearsing, None).await.ok();
    assert!(rehearsed.as_ref().is_some_and(
        |one| one.rehearsed && one.installing.iter().any(|install| install.plugin == PART)
    ));
    assert_eq!(counted(reading(&ctx).await), Some(0));

    let switched = switch(&ctx, unanswered.and_then(yes)).await;
    assert!(no_offer(&switched), "{switched:?}");
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

/// A start at boot starts everything the forms hold but the part waiting for its install.
#[tokio::test]
async fn a_boot_starts_all_but_the_part_waiting() {
    let serving = watching();
    let ctx = fresh("offline-boot", &serving);

    let waiting = crate::app::engine::without_waiting(&ctx, &library()).await;

    let Ok(Some((started, offline))) = waiting else {
        unreachable!("a part waits for its install: {waiting:?}");
    };
    assert!(offline.installs.iter().all(|one| one.plugin == PART));
    assert!(!started.iter().any(|service| service == PART));
    assert!(
        started.iter().any(|service| service == "navidrome"),
        "{started:?}"
    );
}

/// What runs inside a waiting part's network, and what runs inside that, is left out with
/// it, since Compose starts the part a service runs through; nothing else is.
#[test]
fn what_runs_through_a_waiting_part_is_left_out_with_it() {
    use crate::topology::Placed;
    let placed = std::collections::BTreeMap::from([
        (
            "qbittorrent".to_owned(),
            Placed::Inside("gluetun".to_owned()),
        ),
        (
            "seeding".to_owned(),
            Placed::Inside("qbittorrent".to_owned()),
        ),
        ("sonarr".to_owned(), Placed::Nowhere),
    ]);

    let mut left = crate::app::engine::left_out(vec!["gluetun".to_owned()], &placed);
    left.sort();

    assert_eq!(left, ["gluetun", "qbittorrent", "seeding"]);
    assert_eq!(
        crate::app::engine::left_out(vec!["jellyfin".to_owned()], &placed),
        ["jellyfin"]
    );
}

/// Nothing is left out at boot where every part the forms hold is installed or has run.
#[tokio::test]
async fn a_boot_leaves_nothing_out_where_nothing_waits() {
    let serving = watching();
    let ctx = fresh("offline-boot-none", &serving);
    ran(&stack_of(&ctx), PART);

    let waiting = crate::app::engine::without_waiting(&ctx, &library()).await;

    assert!(waiting.is_ok_and(|waiting| waiting.is_none()));
}

/// The plugins a start over every form offers to install on `ctx`.
async fn offered_over_everything(ctx: &Ctx) -> Vec<String> {
    crate::app::engine::offline(ctx, &[])
        .await
        .ok()
        .flatten()
        .map(|offline| offline.installs.into_iter().map(|one| one.plugin).collect())
        .unwrap_or_default()
}

/// Torrents chosen without a VPN are offered the torrent client's install and never the
/// egress guard's.
#[tokio::test]
async fn torrents_chosen_without_a_vpn_are_offered_no_egress_guard() {
    let serving = watching();
    let mut ctx = super::embedding::unmoved("offline-unguarded", &serving);
    ctx.settings.protocols = crate::config::Protocols::both();
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let id = |pick: fn(&lemonfiber_manifest::Service) -> bool| {
        manifest
            .iter()
            .flat_map(|one| &one.services)
            .find(|service| pick(service))
            .map(|service| service.id.clone())
            .unwrap_or_default()
    };
    let guard = id(lemonfiber_manifest::Service::guards_egress);
    let client = id(|service| {
        service.network.as_ref().and_then(|network| network.via())
            == Some(lemonfiber_contract::capabilities::network::egress::CAPABILITY)
    });
    for service in [&guard, &client] {
        let _ = std::fs::remove_dir_all(crate::plugin::configuration(&stack_of(&ctx), service));
    }

    let guarded = offered_over_everything(&ctx).await;
    assert!(
        guarded.contains(&guard) && guarded.contains(&client),
        "{guarded:?}"
    );

    ctx.settings.vpn_declined = true;
    let unguarded = offered_over_everything(&ctx).await;
    assert!(unguarded.contains(&client), "{unguarded:?}");
    assert!(!unguarded.contains(&guard), "{unguarded:?}");
}

mod claimed;
mod failing;

/// A yes to an install is refused by every start of the form before the part is installed
/// where the engine cannot hold the rules of a fence the form needs.
#[tokio::test]
async fn a_start_answering_the_offer_installs_nothing_on_an_engine_that_cannot_hold_a_fence() {
    let serving = watching();
    let ctx = fresh("offline-unheld", &serving);
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());
    let ctx = ctx.with_program(lemonfiber_fixtures::proving::Proving::exiting(
        1,
        "nft: Operation not permitted",
    ));

    let upped = up(&ctx, offer.clone()).await.err();
    let switched = switch(&ctx, offer.clone()).await.err();
    let streamed = crate::app::start_progress(&ctx, &library(), &[], offer.as_ref())
        .await
        .err();

    for refused in [upped, switched, streamed] {
        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(crate::error::codes::stack::FENCE_UNHELD),
            "{refused:?}"
        );
    }
    assert!(!started(&serving));
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// Every reading of a form that would install a part estimates the memory of what that part
/// brings: the preview, a rehearsal and a start answered with the offer alike.
#[tokio::test]
async fn a_part_a_start_would_install_is_counted_in_every_estimate_of_the_form() {
    let serving = watching();
    let ctx = fresh("offline-estimated", &serving);
    let rehearsing = ctx.clone().rehearsing();
    let plans = [
        crate::app::engine::preview(&ctx, &library()).await.ok(),
        up(&rehearsing, None).await.ok().map(|report| report.plan),
        up(&ctx, None).await.ok().map(|report| report.plan),
        switch(&rehearsing, None)
            .await
            .ok()
            .map(|report| report.plan),
        switch(&ctx, None).await.ok().map(|report| report.plan),
    ];

    let estimates: Vec<_> = plans.iter().flatten().map(|plan| &plan.footprint).collect();
    assert_eq!(estimates.len(), plans.len());
    for estimate in &estimates {
        assert!(
            estimate
                .unestimated
                .iter()
                .any(|service| service == ADAPTER),
            "{estimate:?}"
        );
        assert_eq!(Some(estimate), estimates.first());
    }
}

/// The estimate of a form while every part it holds waits for its install is the estimate
/// of it once they are installed, over the parts the bundle pins that the stack declares.
#[tokio::test]
async fn an_estimate_before_the_offer_is_taken_is_the_one_after_it() {
    let serving = watching();
    let ctx = fresh("offline-estimates", &serving);
    let parts = crate::test_support::adapted::installed_parts();
    for part in &parts {
        let _ =
            std::fs::remove_dir_all(crate::plugin::configuration(&stack_of(&ctx), &part.plugin));
    }
    let estimated = async || {
        crate::app::engine::preview(&ctx, &library())
            .await
            .map(|mut plan| {
                plan.footprint.unestimated.sort_unstable();
                (plan.installing.len(), plan.footprint)
            })
            .unwrap_or_default()
    };

    let (offered, before) = estimated().await;
    let services = ctx
        .stack
        .checked_manifest(ctx.today())
        .map(|manifest| manifest.services)
        .unwrap_or_default();
    let mut register = crate::plugin::Register::empty();
    for part in parts {
        if services.iter().any(|one| one.id == part.plugin) {
            assert!(register.record(part).is_ok());
        }
    }
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let (left, after) = estimated().await;

    assert!(offered > 1 && left == 0, "{offered} offered, {left} left");
    assert!(before.unestimated.len() > 1, "{before:?}");
    assert_eq!(before, after);
}

/// A start at login while an install waits names the adapters of what it starts, and none of
/// what waits.
#[tokio::test]
async fn a_start_at_login_beside_a_waiting_install_brings_the_adapters_of_the_rest() {
    let serving = watching();
    let ctx = fresh("offline-login", &serving);
    let mut register = crate::plugin::Register::empty();
    for part in crate::test_support::adapted::installed_parts() {
        if part.plugin != PART {
            assert!(register.record(part).is_ok());
        }
    }
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());

    let waiting = crate::app::engine::without_waiting(&ctx, &library()).await;

    let started = waiting
        .ok()
        .flatten()
        .map(|(started, _)| started)
        .unwrap_or_default();
    let starts = |service: &str| started.iter().any(|one| one == service);
    assert!(starts("seerr") && starts("seerr-adapter"), "{started:?}");
    assert!(!starts(PART) && !starts(ADAPTER), "{started:?}");
}
