//! The routes the phones that asked to be woken are kept through.

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::phones::{a_phone_key, a_phone_secret};
use lemonfiber_fixtures::ports::Chance;

use lemonfiber_api::events::dashboard::Dashboard;
use lemonfiber_api::events::live::Gathers as _;
use lemonfiber_core::alert::{Alert, Moment, Notification, Outbox};
use lemonfiber_core::ports::http::Http;
use lemonfiber_core::push::run::{asked, Asked, WAITED_FOR};
use lemonfiber_error::Severity;

use crate::door::*;
use crate::what_a_key_admits::{code, presented, sent, HERE, NEXT_DOOR};

/// A machine keeping its files beneath a directory named for `named`, and its own token.
pub(crate) fn a_machine(named: &str) -> (axum::Router, String) {
    housed(&format!("push-{named}"), Chance::exactly(None))
}

/// A machine set up beneath directories named for `named`, drawing what it draws by
/// `chance`, and its own token.
pub(crate) fn housed(named: &str, chance: Chance) -> (axum::Router, String) {
    let admission = keeping(named);
    let mut ctx = world(Some(admission.to_path_buf()), chance);
    let env = a_directory(&format!("{named}-env")).within(".env");
    if let Some(dir) = env.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.settings.stack_dir = env.parent().map(|dir| dir.join("stack"));
    let admitting = unhoused();
    let (router, token) = surface(ctx.holding(env).holding(admission), &admitting);
    (router, token.as_str().to_owned())
}

/// A registration under `name` at `endpoint`, as a phone asks it.
pub(crate) fn registering(name: &str, endpoint: &str) -> String {
    serde_json::json!({
        "name": name,
        "endpoint": endpoint,
        "p256dh": a_phone_key(),
        "auth": a_phone_secret(),
    })
    .to_string()
}

/// The value at `pointer` in an answer's body.
pub(crate) fn read(body: &str, pointer: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|reply| {
            reply
                .pointer(pointer)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

/// An endpoint registered is listed without its keys, and removed by name.
#[tokio::test]
async fn an_endpoint_is_registered_listed_and_removed() {
    let (router, token) = a_machine("kept");
    let body = registering("pixel", "https://push.example/abc");
    let (registered, _) = sent(
        router.clone(),
        "POST",
        "/api/push-endpoints",
        &token,
        Some((HERE, false)),
        &body,
    )
    .await;
    assert_eq!(
        read(&registered.body, "/kind"),
        "push-endpoint",
        "{}",
        registered.body
    );

    let listed = presented(
        router.clone(),
        "GET",
        "/api/push-endpoints",
        &token,
        Some((HERE, false)),
    )
    .await;
    assert_eq!(read(&listed.body, "/kind"), "push-endpoints");
    assert_eq!(read(&listed.body, "/data/endpoints/0/name"), "pixel");
    assert_eq!(read(&listed.body, "/data/endpoints/0/host"), "push.example");
    assert_eq!(
        read(&listed.body, "/data/endpoints/0/fingerprint"),
        "f7a263f8786e9f95"
    );
    for answer in [&registered.body, &listed.body] {
        assert!(!answer.contains("push.example/abc"), "{answer}");
    }
    assert!(!listed.body.contains("auth"), "{}", listed.body);
    assert!(!listed.body.contains("p256dh"), "{}", listed.body);

    let (again, _) = sent(
        router.clone(),
        "POST",
        "/api/push-endpoints",
        &token,
        Some((HERE, false)),
        &body,
    )
    .await;
    assert_eq!(code(&again), "PUSH-2", "{}", again.body);

    let removed = presented(
        router.clone(),
        "DELETE",
        "/api/push-endpoints/pixel",
        &token,
        Some((HERE, false)),
    )
    .await;
    assert_eq!(read(&removed.body, "/data/removed"), "pixel");

    let gone = presented(
        router,
        "DELETE",
        "/api/push-endpoints/pixel",
        &token,
        Some((HERE, false)),
    )
    .await;
    assert_eq!(code(&gone), "PUSH-5", "{}", gone.body);
}

/// An address that is not https is refused, and so is a request that is not a registration.
#[tokio::test]
async fn what_is_not_a_registration_is_refused() {
    let (router, token) = a_machine("refused");
    let (plain, _) = sent(
        router.clone(),
        "POST",
        "/api/push-endpoints",
        &token,
        Some((HERE, false)),
        &registering("pixel", "http://push.example/abc"),
    )
    .await;
    assert_eq!(code(&plain), "PUSH-3", "{}", plain.body);

    let (stray, _) = sent(
        router,
        "POST",
        "/api/push-endpoints",
        &token,
        Some((HERE, false)),
        r#"{"name":"pixel"}"#,
    )
    .await;
    assert_eq!(code(&stray), "ASK-11", "{}", stray.body);
}

/// A registration carries a secret, so it does not cross a network in the clear.
#[tokio::test]
async fn a_registration_does_not_cross_a_network_in_the_clear() {
    let (router, token) = a_machine("clear");
    let (crossed, _) = sent(
        router,
        "POST",
        "/api/push-endpoints",
        &token,
        Some((NEXT_DOOR, false)),
        &registering("pixel", "https://push.example/abc"),
    )
    .await;
    assert!(crossed.status.is_client_error(), "{}", crossed.body);
    assert!(!code(&crossed).starts_with("PUSH"), "{}", crossed.body);
}

/// The outbox beside `env`, holding one alert said.
fn an_alert_said(env: &std::path::Path) {
    let mut outbox = Outbox::new();
    outbox.owe([Alert {
        id: Some(Alert::named("service.sonarr", 1)),
        check: "service.sonarr".to_owned(),
        kind: "service.down".to_owned(),
        notification: Notification::Problem,
        moment: Moment::Onset,
        severity: Severity::Warning,
        summary: "it broke".to_owned(),
        meaning: "nothing works".to_owned(),
        remedies: Vec::new(),
        affected: vec!["service.sonarr".to_owned()],
        exit: None,
    }]);
    let _ = fs::write(
        env.with_file_name("outbox.json"),
        serde_json::to_string(&outbox).unwrap_or_default(),
    );
}

/// A read answers in the time it took before while a message it owed is still hanging at
/// the endpoint, which is reached all the same.
#[tokio::test]
async fn a_hanging_endpoint_leaves_the_reads_time_unchanged() {
    let env = a_directory("push-hanging").within(".env");
    if let Some(dir) = env.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let hanging = Fake::distributing(vec![("", Answer::Hanging)]);
    let ctx = lemonfiber_testing::a_context()
        .runner(Arc::new(lemonfiber_fixtures::ports::Idle))
        .settings(lemonfiber_core::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: env.parent().map(|dir| dir.join("stack")),
            ..lemonfiber_core::config::Settings::default()
        })
        .build()
        .with_http(Arc::clone(&hanging) as Arc<dyn Http>);
    let registered = asked(
        &ctx,
        Asked::Register {
            name: "pixel".to_owned(),
            endpoint: "https://push.example/abc".to_owned(),
            p256dh: read(&registering("pixel", "x"), "/p256dh"),
            auth: read(&registering("pixel", "x"), "/auth"),
            owner: None,
        },
    );
    assert!(registered.is_ok());
    let dashboard = Dashboard::against(Arc::new(ctx));

    let started = std::time::Instant::now();
    dashboard.gather(false).await;
    let alone = started.elapsed();
    assert!(hanging.octets().is_empty(), "nothing is owed yet");

    an_alert_said(&env);
    let started = std::time::Instant::now();
    dashboard.gather(false).await;
    let hung = started.elapsed();

    let reached = tokio::time::timeout(Duration::from_secs(5), async {
        while hanging.octets().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(reached.is_ok(), "the message was never sent");
    assert!(
        hung < alone + WAITED_FOR / 2,
        "{hung:?} beside {alone:?}: the read waited on the endpoint"
    );
}

/// The operator reads the key a browser subscribes with, the same on every read, and a wake
/// nobody sent has nothing to read.
#[tokio::test]
async fn the_key_is_read_and_a_wake_nobody_sent_is_not() {
    let (router, token) = a_machine("signing");
    let key = |router| {
        presented(
            router,
            "GET",
            "/api/push-endpoints/key",
            &token,
            Some((HERE, false)),
        )
    };

    let first = key(router.clone()).await;
    let again = key(router.clone()).await;
    assert_eq!(read(&first.body, "/kind"), "push-key", "{}", first.body);
    assert_eq!(
        read(&first.body, "/data/public_key").len(),
        87,
        "{}",
        first.body
    );
    assert_eq!(first.body, again.body);

    let unsent = presented(router, "GET", "/api/wakes/w1", &token, Some((HERE, false))).await;
    assert_eq!(unsent.status, StatusCode::NOT_FOUND, "{}", unsent.body);
    assert_eq!(code(&unsent), "PUSH-7", "{}", unsent.body);
}

/// A key of any scope is refused at every route.
#[tokio::test]
async fn a_key_may_not_keep_push_endpoints() {
    let keys = crate::what_a_key_admits::keeping_keys("push");
    let admitting = unhoused();
    let (router, _) = surface(
        keeping_at(world(None, Chance::cycling()), &keys.kept),
        &admitting,
    );
    let body = registering("pixel", "https://push.example/abc");
    for (method, path, body) in [
        ("GET", "/api/push-endpoints", "{}"),
        ("POST", "/api/push-endpoints", body.as_str()),
        ("DELETE", "/api/push-endpoints/pixel", "{}"),
        ("GET", "/api/push-endpoints/key", "{}"),
        ("GET", "/api/wakes/w1", "{}"),
    ] {
        let (answer, _) = sent(
            router.clone(),
            method,
            path,
            keys.act.as_str(),
            Some((HERE, false)),
            body,
        )
        .await;
        assert_eq!(
            answer.status,
            StatusCode::FORBIDDEN,
            "{method} {}",
            answer.body
        );
    }
}
