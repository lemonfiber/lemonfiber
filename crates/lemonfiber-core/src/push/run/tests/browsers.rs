//! A browser woken through its vendor's push service only while the operator lets it be,
//! the key it subscribes with, and what each wake said read back by whoever registered it.

use std::sync::Arc;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use lemonfiber_fixtures::household::Recognising;
use lemonfiber_fixtures::phones::{a_phone_key, a_phone_secret};
use lemonfiber_fixtures::ports::Stopped;
use ring::agreement::{EphemeralPrivateKey, ECDH_P256};
use ring::rand::SystemRandom;

use super::{alert, machine, messages, owed, refused, registering, soon};
use crate::alert::Moment;
use crate::app::{Ctx, Outcome};
use crate::error::codes::push::{BROWSER_PUSH_OFF, NO_WAKE_TO_READ, PUSH_NOT_HTTPS};
use crate::model::DeliveryOutcome;
use crate::ports::service::Household;
use crate::push::run::{asked, Asked, Waking, HELD_FOR};
use crate::push::sealing::tests::opened;

/// Where a browser's vendor wakes it.
const A_BROWSER: &str = "https://fcm.googleapis.com/fcm/send/a-browser";

/// When every machine here is.
const NOW: u64 = 1_800_000_000;

/// A machine keeping its files beneath `name`, its clock at [`NOW`], browsers woken where
/// `browsers`.
fn browsing(name: &str, browsers: bool) -> (Ctx, Arc<lemonfiber_fixtures::http::Fake>) {
    let (mut ctx, distributor) = machine(name, 201);
    ctx.seams.clock = Stopped::at(NOW);
    switched(&ctx, browsers);
    (ctx, distributor)
}

/// Browser waking recorded on or off.
fn switched(ctx: &Ctx, on: bool) {
    let value = if on { "on" } else { "off" };
    let kept = serde_json::json!({
        "schema": 1,
        "written_by": "0.0.0",
        "values": { "LEMONFIBER_BROWSER_PUSH": value },
    });
    let path = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::SETTINGS))
        .unwrap_or_default();
    let _ = std::fs::write(path, kept.to_string());
}

/// A member's registration of their own browser.
fn theirs(name: &str, member: &str) -> Asked {
    Asked::Register {
        name: name.to_owned(),
        endpoint: A_BROWSER.to_owned(),
        p256dh: a_phone_key(),
        auth: a_phone_secret(),
        owner: Some(member.to_owned()),
    }
}

/// The id of the newest wake each endpoint was sent, as kept.
fn sent(ctx: &Ctx) -> Vec<String> {
    super::super::at(ctx)
        .and_then(|path| super::super::read(&path).ok())
        .map(|kept| {
            kept.endpoints
                .iter()
                .filter_map(|one| one.said.last().map(|said| said.id.clone()))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_browser_is_refused_while_browsers_are_not_woken_and_noted_once_they_are() {
    let (ctx, _) = browsing("push-browser-refused", false);
    assert_eq!(
        refused(&ctx, registering("chrome", A_BROWSER)),
        Some(BROWSER_PUSH_OFF)
    );
    assert_eq!(
        refused(&ctx, theirs("ada-chrome", "ada")),
        Some(BROWSER_PUSH_OFF)
    );

    switched(&ctx, true);
    let registered = asked(&ctx, theirs("ada-chrome", "ada"));
    assert!(
        matches!(registered, Ok(Outcome::PushEndpoint(ref one))
            if one.note.as_deref().is_some_and(|note| note.contains("self-hosted posture"))),
        "{registered:?}"
    );
    let phone = asked(&ctx, registering("pixel", "https://push.example/a"));
    assert!(matches!(phone, Ok(Outcome::PushEndpoint(ref one)) if one.note.is_none()));
}

/// A vendor's name spelt with a trailing dot, an address by IP and a look-alike name are
/// each refused whether browsers are woken or not, so none registers past the switch.
#[test]
fn an_endpoint_not_at_a_plain_name_is_refused_whether_browsers_are_woken_or_not() {
    let (ctx, _) = browsing("push-browser-plain", false);
    for on in [false, true] {
        switched(&ctx, on);
        for endpoint in [
            "https://fcm.googleapis.com./fcm/send/a",
            "https://142.250.0.95/fcm/send/a",
            "https://fcm.googl\u{0435}apis.com/fcm/send/a",
        ] {
            assert_eq!(
                refused(&ctx, registering("chrome", endpoint)),
                Some(PUSH_NOT_HTTPS),
                "{endpoint} {on}"
            );
        }
    }
}

#[test]
fn the_key_is_the_operators_and_a_members_only_while_browsers_are_woken() {
    let (ctx, _) = browsing("push-browser-key", false);
    let key = |owner: Option<&str>| {
        asked(
            &ctx,
            Asked::Key {
                owner: owner.map(str::to_owned),
            },
        )
    };

    let operators = key(None);
    assert!(matches!(&operators, Ok(Outcome::PushKey(one)) if one.public_key.len() == 87));
    assert_eq!(
        key(Some("ada")).err().map(|problem| problem.code),
        Some(BROWSER_PUSH_OFF)
    );

    switched(&ctx, true);
    assert_eq!(key(Some("ada")).ok(), operators.ok());
}

#[test]
fn no_key_is_answered_where_the_secret_store_cannot_be_read() {
    let (ctx, _) = browsing("push-browser-no-key", true);
    let store = crate::settings::secrets_at(&ctx).unwrap_or_default();
    assert!(std::fs::create_dir_all(&store).is_ok());

    assert!(asked(&ctx, Asked::Key { owner: None }).is_err());
}

#[tokio::test]
async fn a_browser_already_registered_is_not_woken_once_browsers_are_not() {
    let (ctx, distributor) = browsing("push-browser-asleep", true);
    assert!(asked(&ctx, registering("chrome", A_BROWSER)).is_ok());
    let ctx = Arc::new(ctx);
    let waking = Waking::default();
    waking.owing(&ctx, &[]);
    switched(&ctx, false);

    waking.owing(&ctx, &[alert("service.sonarr", Moment::Onset)]);

    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!((messages(&distributor), owed(&ctx)), (0, vec![0]));
}

#[tokio::test]
async fn what_a_wake_said_is_read_back_by_whoever_registered_it_for_a_day() {
    const SENT: &str = "sonarr: Something needs attention. The console says what: lemonfiber ui";
    let (ctx, distributor) = browsing("push-wake-read", false);
    assert!(asked(&ctx, registering("pixel", "https://push.example/a")).is_ok());
    let ctx = Arc::new(ctx);
    let waking = Waking::default();
    waking.owing(&ctx, &[]);
    let onset = alert("service.sonarr", Moment::Onset);
    waking.owing(&ctx, std::slice::from_ref(&onset));
    assert!(soon(|| messages(&distributor) == 1 && sent(&ctx).len() == 1).await);
    let id = sent(&ctx).pop().unwrap_or_default();
    let read = |ctx: &Ctx, owner: Option<&str>| {
        asked(
            ctx,
            Asked::Said {
                id: id.clone(),
                owner: owner.map(str::to_owned),
            },
        )
    };

    let operators = read(&ctx, None);
    assert!(
        matches!(&operators, Ok(Outcome::Wake(wake))
            if wake.id == id && wake.title == "lemonfiber" && wake.says == SENT
                && wake.sent.seconds() == NOW),
        "{operators:?}"
    );
    let kept = crate::push::run::kept_at(&ctx)
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    assert!(kept.contains(SENT), "{kept}");
    assert!(!kept.contains(&onset.summary), "{kept}");
    assert_eq!(
        read(&ctx, Some("ada")).err().map(|problem| problem.code),
        Some(NO_WAKE_TO_READ)
    );
    let mut a_day_on = (*ctx).clone();
    a_day_on.seams.clock = Stopped::at(NOW + HELD_FOR);
    assert_eq!(
        read(&a_day_on, None).err().map(|problem| problem.code),
        Some(NO_WAKE_TO_READ)
    );
}

#[tokio::test]
async fn a_members_own_browser_is_told_only_that_something_is_ready_in_the_households_words() {
    let (ctx, distributor) = browsing("push-wake-ready", true);
    let household: Arc<dyn Household> = Recognising::knowing("ada");
    let ctx = ctx.with_household(Arc::new(household));
    assert!(asked(&ctx, theirs("ada-chrome", "ada")).is_ok());
    crate::push::telling::ready(&ctx, "ada");
    let ctx = Arc::new(ctx);
    Waking::default().owing(&ctx, &[]);
    assert!(soon(|| messages(&distributor) == 1 && sent(&ctx).len() == 1).await);
    let id = sent(&ctx).pop().unwrap_or_default();

    let theirs = asked(
        &ctx,
        Asked::Said {
            id: id.clone(),
            owner: Some("ada".to_owned()),
        },
    );
    assert!(
        matches!(&theirs, Ok(Outcome::Wake(wake))
            if wake.title == crate::notify::sending::HOUSEHOLD_TITLE
                && wake.says == crate::notify::fanning::READY),
        "{theirs:?}"
    );
    assert_eq!(
        asked(&ctx, Asked::Said { id, owner: None })
            .err()
            .map(|problem| problem.code),
        Some(NO_WAKE_TO_READ)
    );
}

/// A browser the operator registers from the console under a name they typed is sent that
/// name sealed beside the wake's id, and its worker confirms the wake under it.
#[tokio::test]
async fn a_browser_registered_from_the_console_under_a_typed_name_has_its_wake_confirmed() {
    let (ctx, distributor) = browsing("push-wake-typed", true);
    let browser = EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new());
    let public = browser
        .as_ref()
        .ok()
        .and_then(|browser| browser.compute_public_key().ok());
    let (Ok(browser), Some(public)) = (browser, public) else {
        unreachable!("a browser's key is made");
    };
    let typed = "kitchen-laptop";
    let registered = asked(
        &ctx,
        Asked::Register {
            name: typed.to_owned(),
            endpoint: A_BROWSER.to_owned(),
            p256dh: URL_SAFE_NO_PAD.encode(public.as_ref()),
            auth: a_phone_secret(),
            owner: None,
        },
    );
    assert!(registered.is_ok(), "{registered:?}");
    let ctx = Arc::new(ctx);
    let waking = Waking::default();
    waking.owing(&ctx, &[]);
    waking.owing(&ctx, &[alert("service.sonarr", Moment::Onset)]);
    assert!(soon(|| messages(&distributor) == 1 && sent(&ctx).len() == 1).await);

    let secret = URL_SAFE_NO_PAD.decode(a_phone_secret()).unwrap_or_default();
    let wake = distributor
        .octets()
        .pop()
        .and_then(|(_, coded)| opened(browser, public.as_ref(), &secret, &coded))
        .and_then(|opened| serde_json::from_slice::<serde_json::Value>(&opened).ok());
    let id = sent(&ctx).pop().unwrap_or_default();
    assert_eq!(
        wake,
        Some(serde_json::json!({ "wake": true, "id": id, "name": typed }))
    );
    let name = wake
        .as_ref()
        .and_then(|wake| wake.get("name"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();

    let confirmed = asked(
        &ctx,
        Asked::Woken {
            name: name.to_owned(),
            id,
            owner: None,
        },
    );
    assert!(confirmed.is_ok(), "{confirmed:?}");
    let kept = super::super::at(&ctx).and_then(|path| super::super::read(&path).ok());
    assert!(
        kept.is_some_and(|kept| kept.endpoints.iter().any(|one| one.name == typed
            && one.proven.is_some()
            && one
                .last
                .as_ref()
                .is_some_and(|last| last.outcome == DeliveryOutcome::Confirmed))),
        "the endpoint {typed} is proven by its own confirmation"
    );
}
