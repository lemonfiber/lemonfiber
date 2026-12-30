//! `lemonfiber credentials grant <plugin> core` and its revoke: read first, then every service
//! of the plugin at once, the keys the core minted stopping with the grant, each fence created
//! again, and both undone as any grant is.

use std::sync::Arc;

use lemonfiber_fixtures::ports::Stopped;

use super::changing::{machine, running, Machine};
use crate::app::plugins::granting::{grant, revoke};
use crate::credential::{CoreKey, GrantState, Granted, Inventory, Opens, Renewed};
use crate::instant::Instant;
use crate::journal::Kind;
use crate::notify::events::minted;
use crate::plugin::{Grant, Installed};
use crate::settings::kept;
use crate::test_support::fencing;
use crate::test_support::letting::{
    a_renderer, a_renderer_let_through, letting, listened, opening, recorded, PORT, RENDERER,
    RENDERER_ADAPTER,
};

/// Every service of the renderer, as it is created again.
const BOTH: [&str; 2] = [RENDERER, RENDERER_ADAPTER];

/// A machine holding the renderer as `installed` records it, its services running behind their
/// fences and the core listened on.
fn holding(name: &str, installed: &Installed) -> Machine {
    let mut machine = machine(
        name,
        running(&[
            RENDERER,
            "charts-fence",
            RENDERER_ADAPTER,
            "charts-adapter-fence",
        ]),
    );
    machine.ctx = machine.ctx.with_program(fencing::alone());
    machine.ctx.settings.companion = machine.env.parent().map(std::path::Path::to_path_buf);
    recorded(&machine.ctx, installed.clone());
    listened(&machine.ctx, PORT);
    if let Some(directory) = crate::app::project::directory(&machine.ctx) {
        fencing::kept(&machine.ctx, &directory, installed);
    }
    let text = machine
        .ctx
        .stack
        .checked_manifest(machine.ctx.today())
        .map(|manifest| {
            crate::app::project::current(&machine.ctx, &manifest, std::slice::from_ref(installed))
                .text
        })
        .unwrap_or_default();
    assert!(crate::app::project::kept(&machine.ctx, &text).is_ok());
    machine
}

/// What the record on `machine` lets reach the core now.
fn let_through(machine: &Machine) -> Vec<String> {
    crate::app::plugins::read(&machine.ctx)
        .ok()
        .and_then(|register| register.holds(RENDERER).map(|one| one.granted.clone()))
        .unwrap_or_default()
        .iter()
        .filter_map(Grant::reaching)
        .map(str::to_owned)
        .collect()
}

/// Every grant change the journal on `machine` holds, as the service and whether it was given,
/// and when the last was made.
fn journalled(machine: &Machine) -> (Vec<(String, bool)>, Option<Instant>) {
    let changes = crate::app::targets::layout(&machine.ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default();
    let grants = changes.iter().filter_map(|change| match &change.kind {
        Kind::Granted { grant, given, .. } => {
            Some((grant.reaching()?.to_owned(), *given, change.at))
        }
        _ => None,
    });
    let every: Vec<_> = grants.collect();
    let last = every.last().map(|(_, _, at)| *at);
    (
        every
            .into_iter()
            .map(|(service, given, _)| (service, given))
            .collect(),
        last,
    )
}

/// The services `machine` holds a key of for telling the core what happened.
fn keyed(machine: &Machine) -> Vec<String> {
    let at = machine
        .env
        .with_file_name(crate::config::paths::NOTIFY_EVENTS);
    kept::read::<crate::notify::events::Keyed>(&at)
        .map(|kept| kept.keys.into_keys().collect())
        .unwrap_or_default()
}

/// Whether the project on `machine` opens any fence to the core.
fn opened(machine: &Machine) -> bool {
    crate::app::project::held(&machine.ctx)
        .is_some_and(|text| text.contains(crate::fence::CORE) && text.contains(&opening()))
}

/// Whether a command brought each of `services` up on `machine`.
fn brought_up(machine: &Machine, services: &[&str]) -> bool {
    machine.runner.seen().iter().any(|argv| {
        argv.iter().any(|word| word == "up")
            && services
                .iter()
                .all(|service| argv.iter().any(|word| word == service))
    })
}

/// Stop the renderer on `machine` reaching the core, answering the offer it reads.
async fn stopped(machine: &Machine) -> Option<crate::credential::Revoked> {
    let read = revoke(&machine.ctx, RENDERER, "core", None).await;
    let offer = read.map(|(read, _)| read.agreement).unwrap_or_default();
    revoke(&machine.ctx, RENDERER, "core", Some(&offer))
        .await
        .map(|(revoked, _)| revoked)
        .ok()
}

#[tokio::test]
async fn a_revoke_is_read_first_then_stops_every_service_its_keys_and_its_opening() {
    let machine = holding("letting-revoked", &a_renderer_let_through());
    assert!(minted(&machine.ctx, RENDERER_ADAPTER).is_ok());
    assert!(minted(&machine.ctx, "another").is_ok());
    assert!(opened(&machine));

    let read = revoke(&machine.ctx, RENDERER, " CORE ", None).await;
    let Ok((read, _)) = read else {
        unreachable!("{read:?}")
    };
    assert!(!read.ended);
    assert_eq!(read.restarts, BOTH);
    assert_eq!(let_through(&machine).len(), 2);
    assert_eq!(keyed(&machine), ["another", RENDERER_ADAPTER]);

    let moved = revoke(&machine.ctx, RENDERER, "core", Some("moved")).await;
    assert!(moved.is_err());
    assert_eq!(let_through(&machine).len(), 2);

    let ended = revoke(&machine.ctx, RENDERER, "core", Some(&read.agreement)).await;
    let Ok((ended, _)) = ended else {
        unreachable!("{ended:?}")
    };
    assert!(ended.ended, "{ended:?}");
    assert_eq!(ended.keys, [telling(Renewed::LettingThrough)]);
    assert!(!ended.held);
    assert_eq!(ended.rotate, None);
    assert_eq!(ended.unrestarted, None);
    assert!(let_through(&machine).is_empty());
    assert_eq!(keyed(&machine), ["another"]);
    assert_eq!(
        journalled(&machine).0,
        [
            (RENDERER.to_owned(), false),
            (RENDERER_ADAPTER.to_owned(), false)
        ]
    );
    assert!(!opened(&machine));
    assert!(brought_up(&machine, &BOTH), "{:?}", machine.runner.seen());
}

/// **A key that cannot be taken away is never said to have stopped.** The revoke is refused,
/// and the plugin is still recorded as let through.
#[tokio::test]
async fn a_revoke_whose_key_cannot_be_taken_away_is_refused() {
    let machine = holding("letting-unkeyed", &a_renderer_let_through());
    let at = machine
        .env
        .with_file_name(crate::config::paths::NOTIFY_EVENTS);
    assert!(std::fs::write(at, "{").is_ok());

    assert!(stopped(&machine).await.is_none());
    assert_eq!(let_through(&machine).len(), 2);
}

/// **An engine that does not say what runs is said, never taken as nothing running**: the
/// grant is over and its keys with it, and the fence may still be open.
#[tokio::test]
async fn a_revoke_that_cannot_read_what_runs_says_its_fence_may_still_be_open() {
    let mut machine = holding("letting-unread", &a_renderer_let_through());
    machine.ctx.seams.engine = Arc::new(lemonfiber_fixtures::support::Reporting::absent());

    let ended = stopped(&machine).await;

    assert!(ended.is_some_and(|ended| ended.ended
        && ended
            .unrestarted
            .is_some_and(|why| why.contains("what runs could not be read"))),);
    assert!(let_through(&machine).is_empty());
}

#[tokio::test]
async fn a_plugin_with_nothing_to_let_or_to_stop_is_refused_naming_neither() {
    let machine = holding("letting-nothing", &a_renderer());
    let let_already = holding("letting-already", &a_renderer_let_through());

    for refused in [
        revoke(&machine.ctx, RENDERER, "core", None).await.err(),
        grant(&machine.ctx, "elsewhere", "core", None).await.err(),
        grant(&let_already.ctx, RENDERER, "core", None).await.err(),
    ] {
        assert_eq!(
            refused.map(|problem| problem.code),
            Some(crate::error::codes::plugin::NO_GRANT)
        );
    }
}

#[tokio::test]
async fn a_grant_is_read_first_then_lets_every_service_waiting_through_at_once() {
    let machine = holding("letting-given", &a_renderer());

    let read = grant(&machine.ctx, RENDERER, "core", None).await;
    let Ok((read, _)) = read else {
        unreachable!("{read:?}")
    };
    assert!(!read.given);
    assert_eq!(read.restarts, BOTH);
    assert_eq!(read.core, None);
    assert!(let_through(&machine).is_empty());

    let given = grant(&machine.ctx, RENDERER, "core", Some(&read.agreement)).await;
    let Ok((given, _)) = given else {
        unreachable!("{given:?}")
    };
    assert!(given.given);
    assert!(given.grant.at.is_some());
    assert!(given.core.is_some());
    assert_eq!(let_through(&machine), BOTH);
    assert_eq!(
        journalled(&machine).0,
        [
            (RENDERER.to_owned(), true),
            (RENDERER_ADAPTER.to_owned(), true)
        ]
    );
    assert!(brought_up(&machine, &BOTH), "{:?}", machine.runner.seen());
}

#[tokio::test]
async fn a_rehearsed_grant_or_revoke_changes_nothing() {
    let waiting = holding("letting-rehearsed", &a_renderer());
    let ctx = waiting.ctx.clone().rehearsing();
    let read = grant(&ctx, RENDERER, "core", None).await;
    let offer = read.map(|(read, _)| read.agreement).unwrap_or_default();
    let given = grant(&ctx, RENDERER, "core", Some(&offer)).await;
    assert!(given.is_ok_and(|(given, _)| !given.given));
    assert!(let_through(&waiting).is_empty());

    let held = holding("letting-rehearsed-end", &a_renderer_let_through());
    assert!(minted(&held.ctx, RENDERER_ADAPTER).is_ok());
    let ctx = held.ctx.clone().rehearsing();
    let read = revoke(&ctx, RENDERER, "core", None).await;
    let offer = read.map(|(read, _)| read.agreement).unwrap_or_default();
    let ended = revoke(&ctx, RENDERER, "core", Some(&offer)).await;
    assert!(ended.is_ok_and(|(ended, _)| !ended.ended));
    assert_eq!(keyed(&held), [RENDERER_ADAPTER]);
    assert!(journalled(&held).0.is_empty());
}

#[tokio::test]
async fn the_credentials_list_each_service_let_through_and_each_that_waits() {
    let half = Installed {
        granted: vec![letting(RENDERER, Some(1))],
        ..a_renderer()
    };
    let machine = holding("letting-listed", &half);

    let listed = crate::app::credentials::credentials(&machine.ctx, crate::app::Asking::Read).await;

    assert_eq!(
        listed.map(|listed| listed.grants).ok(),
        Some(vec![
            Granted::of(RENDERER, &letting(RENDERER, Some(1))),
            Granted::waiting(RENDERER, &letting(RENDERER_ADAPTER, None)),
        ])
    );
}

#[tokio::test]
async fn undoing_a_revoke_lets_it_through_again_and_undoing_that_stops_its_keys_again() {
    let mut machine = holding("letting-undone", &a_renderer_let_through());
    assert!(stopped(&machine).await.is_some_and(|ended| ended.ended));
    let (_, at) = journalled(&machine);

    machine.ctx.seams.clock = Stopped::into_today(60);
    let back = crate::app::putting_back::undo(&machine.ctx, at).await;
    assert!(
        back.as_ref().is_ok_and(|back| back.given.len() == 2
            && back
                .given
                .iter()
                .all(|one| one.state == GrantState::Granted && one.credential == "core")
            && matches!(back.noted.as_slice(), [noted]
                if noted.target == RENDERER && noted.because.contains("lemonfiber seed"))),
        "{back:?}"
    );
    assert_eq!(let_through(&machine), BOTH);
    assert!(opened(&machine));
    assert!(minted(&machine.ctx, RENDERER_ADAPTER).is_ok());

    let (_, at) = journalled(&machine);
    machine.ctx.seams.clock = Stopped::into_today(120);
    let gone = crate::app::putting_back::undo(&machine.ctx, at).await;
    assert!(
        gone.as_ref().is_ok_and(|gone| gone.ended.len() == 2
            && gone
                .ended
                .iter()
                .all(|one| !one.held && one.rotate.is_none())),
        "{gone:?}"
    );
    assert!(let_through(&machine).is_empty());
    assert!(keyed(&machine).is_empty());
    assert!(!opened(&machine));
}

#[tokio::test]
async fn a_key_of_a_service_let_through_is_renewed_by_a_seed_until_its_approval_ends() {
    let machine = holding("letting-renewed", &a_renderer_let_through());
    assert!(minted(&machine.ctx, RENDERER_ADAPTER).is_ok());

    assert_eq!(listed(&machine).await.0, [telling(Renewed::Seed)]);
}

/// What the credentials list says of the keys on `machine`: each, and why some are missing.
async fn listed(machine: &Machine) -> (Vec<CoreKey>, Option<String>) {
    crate::app::credentials::credentials(&machine.ctx, crate::app::Asking::Read)
        .await
        .map_or_else(
            |refused| unreachable!("{refused:?}"),
            |listed| (listed.keys, listed.keys_unread),
        )
}

/// What the credentials command answers a revoke of `named` reaching the core, over `agreement`.
async fn revoking(machine: &Machine, named: &str, agreement: Option<String>) -> Option<Inventory> {
    let asked = crate::app::Asking::Revoke {
        plugin: named.to_owned(),
        credential: "core".to_owned(),
        agreement,
    };
    crate::app::credentials::credentials(&machine.ctx, asked)
        .await
        .ok()
}

/// The key the core made for the renderer's adapter to tell it what happened.
fn telling(renewed: Renewed) -> CoreKey {
    CoreKey {
        plugin: Some(RENDERER.to_owned()),
        service: RENDERER_ADAPTER.to_owned(),
        opens: Opens::Events,
        renewed,
        revoke: format!("lemonfiber credentials revoke {RENDERER} core"),
    }
}

/// The key of a service nothing installed brings.
fn orphaned() -> CoreKey {
    CoreKey {
        plugin: None,
        service: "another".to_owned(),
        revoke: "lemonfiber credentials revoke another core".to_owned(),
        ..telling(Renewed::Nothing)
    }
}

#[tokio::test]
async fn a_key_is_listed_and_dropped_without_an_approval_whether_or_not_it_is_managed() {
    for (name, unmanaged) in [("letting-keyed", false), ("letting-keyed-unmanaged", true)] {
        let mut machine = holding(name, &a_renderer());
        if unmanaged {
            machine.ctx.settings.unmanaged = vec![(RENDERER.to_owned(), "by hand".to_owned())];
        }
        assert_eq!(listed(&machine).await, (Vec::new(), None));
        assert!(minted(&machine.ctx, RENDERER_ADAPTER).is_ok());
        assert!(minted(&machine.ctx, "another").is_ok());
        let key = telling(if unmanaged {
            Renewed::Nothing
        } else {
            Renewed::LettingThrough
        });
        assert_eq!(
            listed(&machine).await,
            (vec![orphaned(), key.clone()], None),
            "{name}"
        );

        let read = revoking(&machine, RENDERER, None).await;
        let Some(read) = read.and_then(|read| read.revoked) else {
            unreachable!("{name}: nothing was offered")
        };
        assert!(!read.ended && read.grant.is_none() && read.restarts.is_empty());
        assert_eq!(read.keys.as_slice(), std::slice::from_ref(&key));
        assert_eq!(keyed(&machine), ["another", RENDERER_ADAPTER]);

        let ended = revoking(&machine, RENDERER, Some(read.agreement)).await;
        assert!(
            ended.is_some_and(|ended| ended.keys == [orphaned()]
                && ended
                    .revoked
                    .is_some_and(|revoked| revoked.ended && revoked.keys == [key])),
            "{name}"
        );
        assert_eq!(keyed(&machine), ["another"]);
        assert!(journalled(&machine).0.is_empty());
    }
}

#[tokio::test]
async fn a_key_of_a_service_nothing_here_brings_is_dropped_by_the_command_its_line_names() {
    let machine = holding("letting-orphaned", &a_renderer());
    assert!(minted(&machine.ctx, RENDERER_ADAPTER).is_ok());
    assert!(minted(&machine.ctx, "another").is_ok());

    let read = revoking(&machine, "another", None).await;
    let offer = read
        .and_then(|read| read.revoked)
        .map(|read| read.agreement);
    assert!(offer.is_some());
    let ended = revoking(&machine, "another", offer).await;

    assert!(ended
        .and_then(|ended| ended.revoked)
        .is_some_and(|revoked| revoked.ended && revoked.keys == [orphaned()]));
    assert_eq!(keyed(&machine), [RENDERER_ADAPTER]);
}

#[tokio::test]
async fn keys_that_cannot_be_read_are_said_so_and_only_dropping_them_is_refused() {
    let machine = holding("letting-keys-unread", &a_renderer());
    assert!(minted(&machine.ctx, RENDERER_ADAPTER).is_ok());
    let at = machine
        .env
        .with_file_name(crate::config::paths::METRICS_RENDERER);
    assert!(std::fs::write(&at, "{").is_ok());

    let (keys, unread) = listed(&machine).await;

    assert_eq!(keys, [telling(Renewed::LettingThrough)]);
    assert!(
        unread
            .as_ref()
            .is_some_and(|why| why.contains(crate::config::paths::METRICS_RENDERER)),
        "{unread:?}"
    );
    assert!(revoking(&machine, RENDERER, None).await.is_none());
}

#[tokio::test]
async fn the_renderers_key_is_listed_as_reading_the_numbers() {
    let machine = holding("letting-keyed-metrics", &a_renderer());
    let drawn = serde_json::json!({
        "schema": 1,
        "written_by": "0.1.0",
        "key": crate::ports::digest::sha256("the renderer's key"),
        "of": RENDERER_ADAPTER,
    });
    let at = machine
        .env
        .with_file_name(crate::config::paths::METRICS_RENDERER);
    assert!(std::fs::write(&at, drawn.to_string()).is_ok());

    let (keys, _) = listed(&machine).await;

    let drawing = CoreKey {
        opens: Opens::Metrics,
        ..telling(Renewed::LettingThrough)
    };
    assert_eq!(keys, [drawing]);
}

/// `machine` with a stack only one act holds at a time.
fn one_at_a_time(mut machine: Machine) -> Machine {
    machine.ctx = machine.ctx.with_filesystem(Arc::new(
        lemonfiber_fixtures::remembering::Remembering::default(),
    ));
    machine
}

/// What `act` comes to while another plugin is being installed, which read the record before
/// `act` and writes it with that plugin beside what it read.
async fn while_installing<T>(machine: &Machine, act: impl std::future::Future<Output = T>) -> T {
    let claim = crate::app::engine::claimed(&machine.ctx, "plugin install").await;
    let mut read = crate::app::plugins::read_or_empty(&machine.ctx);
    let installing = async {
        let other = crate::test_support::an_installed("other", Vec::new());
        assert!(read.record(other).is_ok());
        let kept = crate::app::plugins::kept_at(&machine.ctx);
        assert!(crate::app::record::keep(kept.as_deref(), &read).is_ok());
        if let Ok(claim) = claim {
            crate::app::engine::released(claim).await;
        }
    };
    let (came, ()) = tokio::join!(act, installing);
    came
}

/// Whether the plugin installed meanwhile is on the record of `machine`.
fn is_beside(machine: &Machine) -> bool {
    crate::app::plugins::read_or_empty(&machine.ctx)
        .holds("other")
        .is_some()
}

/// An approval withdrawn while another plugin is installed stays withdrawn, by a revoke and by
/// the undo of the grant, and the plugin installed meanwhile is on the record.
#[tokio::test(start_paused = true)]
async fn an_approval_withdrawn_while_a_plugin_is_installed_stays_withdrawn() {
    let machine = one_at_a_time(holding("letting-raced", &a_renderer_let_through()));
    let read = revoking(&machine, RENDERER, None).await;
    let offer = read
        .and_then(|read| read.revoked)
        .map(|read| read.agreement);
    assert!(offer.is_some());

    let ended = Box::pin(while_installing(
        &machine,
        revoking(&machine, RENDERER, offer),
    ))
    .await;

    assert!(ended
        .and_then(|ended| ended.revoked)
        .is_some_and(|revoked| revoked.ended));
    assert!(let_through(&machine).is_empty() && is_beside(&machine));

    let mut machine = one_at_a_time(holding("letting-raced-undo", &a_renderer()));
    let given = granting(&machine).await;
    assert!(given);
    assert_eq!(let_through(&machine), BOTH);
    let (_, at) = journalled(&machine);
    machine.ctx.seams.clock = Stopped::into_today(60);

    let undone = crate::app::putting_back::undo(&machine.ctx, at);
    let undone = Box::pin(while_installing(&machine, undone)).await;

    assert!(undone.is_ok(), "{undone:?}");
    assert!(let_through(&machine).is_empty() && is_beside(&machine));
}

/// Whether the credentials command lets the renderer reach the core, its offer read first.
async fn granting(machine: &Machine) -> bool {
    let asked = |agreement| crate::app::Asking::Grant {
        plugin: RENDERER.to_owned(),
        credential: "core".to_owned(),
        agreement,
    };
    let read = crate::app::credentials::credentials(&machine.ctx, asked(None)).await;
    let offer = read
        .ok()
        .and_then(|read| read.granted)
        .map(|read| read.agreement);
    let given = crate::app::credentials::credentials(&machine.ctx, asked(offer)).await;
    given
        .ok()
        .and_then(|given| given.granted)
        .is_some_and(|given| given.given)
}
