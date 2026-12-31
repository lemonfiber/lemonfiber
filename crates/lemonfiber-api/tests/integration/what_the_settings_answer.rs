//! What the settings answer over the web, and to whom.
//!
//! Only the operator is answered, by the per-run token or an operator session. A
//! member, a key scoped to one, and a `read` or an `act` key are each refused the read,
//! both changes and a secret entered alike.

use std::sync::Arc;

use axum::body::to_bytes;
use axum::http::header;
use axum::Extension;
use lemonfiber_api::actions::{self, named, Arguments, Handed, Refused};
use lemonfiber_api::admission::{Caller, Keyed};
use lemonfiber_api::events::live::Live;
use lemonfiber_api::guard::Token;
use lemonfiber_api::jobs::Jobs;
use lemonfiber_api::read::{self, table};
use lemonfiber_api::router::Serving;
use lemonfiber_core::app::{dispatch, Command, Ctx, Settling};
use lemonfiber_core::config::Settings;
use lemonfiber_core::keys::Scope;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::{Chance, Stopped};

/// A run over the stack this repository carries, keeping its settings in `named`.
fn world(named: &str) -> Ctx {
    let at_scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("settings-web-{named}"));
    let at = at_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::create_dir_all(at.join("config"));
    lemonfiber_testing::a_context()
        .holding(at_scratch)
        .settings(Settings {
            env_file: Some(at.join("config").join(".env")),
            stack_dir: Some(at.join("data").join("stack")),
            ..Settings::default()
        })
        .build()
        .with_random(Arc::new(Chance::cycling()))
}

/// What the routes answered `caller` asking `method` at `path`, as its status and body.
async fn answered(
    ctx: Ctx,
    caller: Caller,
    method: &str,
    path: &str,
    body: &str,
) -> (u16, serde_json::Value) {
    let Some(token) = Token::mint(&Chance::cycling()) else {
        unreachable!("cycling letters always supply bytes");
    };
    let router = actions::routes()
        .merge(read::routes())
        .with_state({
            let ctx: Arc<lemonfiber_core::app::Ctx> = Arc::new(ctx);
            Serving {
                own: crate::own(&ctx),
                ctx,
                token: Arc::new(token),
                bound: lemonfiber_api::guard::Binding::here(8475),
                jobs: Jobs::default(),
                live: Arc::new(Live::opening(Stopped::at(0))),
                kept: Arc::default(),
                answered: Arc::default(),
            }
        })
        .layer(Extension(caller));
    let request = axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(body.to_owned()));
    let Ok(request) = request else {
        unreachable!("a request built from values that are already headers cannot fail");
    };
    let Some(response) = tower::ServiceExt::oneshot(router, request).await.ok() else {
        unreachable!("the router is infallible; its handlers answer rather than fail");
    };
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

/// A key a program holds, admitting `scope`.
fn key(scope: Scope) -> Caller {
    Caller::Key(Keyed {
        name: "a program".to_owned(),
        scope,
    })
}

/// Everyone the settings are not answered to.
fn not_the_operator() -> [Caller; 4] {
    [
        Caller::Member("a7f3".to_owned()),
        key(Scope::Member {
            id: "a7f3".to_owned(),
            name: "ana".to_owned(),
        }),
        key(Scope::Read),
        key(Scope::Act),
    ]
}

/// The secret's value the requests below enter, which no answer may carry.
const ENTERED: &str = "an-entered-key-value";

/// The four requests the settings are asked through, each as a method, a path and a body.
const ASKED: [(&str, &str, &str); 4] = [
    ("GET", table::SETTINGS, ""),
    (
        "POST",
        "/api/actions/settings-set",
        r#"{"values":{"gluetun:countries":"Netherlands"}}"#,
    ),
    (
        "POST",
        "/api/actions/settings-clear",
        r#"{"settings":["gluetun:countries"]}"#,
    ),
    (
        "POST",
        "/api/actions/settings-secret",
        r#"{"secret":"gluetun:wireguard-key","value":"an-entered-key-value"}"#,
    ),
];

#[tokio::test]
async fn the_operator_reads_the_settings_as_the_command_renders_them() {
    let expected = dispatch(Command::Settings(Settling::Read), &world("rendered"))
        .await
        .ok()
        .and_then(|outcome| outcome.envelope().to_json())
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok());
    assert!(expected.is_some(), "the command answered");
    for caller in [Caller::Machine, Caller::Operator] {
        let (status, body) = answered(
            world("rendered"),
            caller.clone(),
            "GET",
            table::SETTINGS,
            "",
        )
        .await;
        assert_eq!(status, 200, "{caller:?}: {body}");
        assert_eq!(Some(body), expected, "{caller:?}");
    }
}

#[tokio::test]
async fn the_operator_is_answered_each_change_with_a_job() {
    for (method, path, body) in &ASKED[1..] {
        let (status, said) = answered(world("changed"), Caller::Machine, method, path, body).await;
        assert_eq!(status, 202, "{path}: {said}");
        assert_eq!(said.pointer("/kind"), Some(&"job".into()), "{path}: {said}");
    }
}

#[tokio::test]
async fn nobody_but_the_operator_reads_or_changes_the_settings() {
    for caller in not_the_operator() {
        for (method, path, body) in ASKED {
            let (status, said) =
                answered(world("refused"), caller.clone(), method, path, body).await;
            assert_eq!(status, 403, "{caller:?} {path}: {said}");
            assert!(!said.to_string().contains(ENTERED), "{caller:?} {path}");
            let code = said
                .pointer("/data/code")
                .and_then(serde_json::Value::as_str);
            assert!(
                matches!(code, Some("ADMIT-6" | "ADMIT-12")),
                "{caller:?} {path}: {said}"
            );
        }
    }
}

#[test]
fn a_change_carries_its_settings_values_and_offer_into_the_command() {
    let given = Arguments {
        values: [
            ("gluetun:countries".to_owned(), String::new()),
            ("gluetun:vpn-type".to_owned(), "openvpn".to_owned()),
        ]
        .into(),
        offer: Some("1a2b3c4d".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        named("settings-set", given.clone()),
        Ok(Command::Settings(Settling::Set {
            values: [
                ("gluetun:countries".to_owned(), String::new()),
                ("gluetun:vpn-type".to_owned(), "openvpn".to_owned()),
            ]
            .into(),
            agreement: Some("1a2b3c4d".to_owned()),
        }))
    );
    assert_eq!(
        named(
            "settings-clear",
            Arguments {
                settings: vec![
                    "gluetun:countries".to_owned(),
                    "gluetun:vpn-type".to_owned()
                ],
                offer: Some("  ".to_owned()),
                ..Arguments::default()
            }
        ),
        Ok(Command::Settings(Settling::Clear {
            settings: vec![
                "gluetun:countries".to_owned(),
                "gluetun:vpn-type".to_owned()
            ],
            agreement: None,
        }))
    );
}

#[test]
fn a_change_naming_no_setting_is_refused_by_what_it_lacks() {
    let missing = |action: &str, argument: &str| {
        Err(Refused::Missing {
            action: action.to_owned(),
            argument: argument.to_owned(),
        })
    };
    assert_eq!(
        named("settings-set", Arguments::default()),
        missing("settings-set", "values")
    );
    assert_eq!(
        named("settings-clear", Arguments::default()),
        missing("settings-clear", "settings")
    );
}

#[test]
fn a_secret_entered_carries_its_name_and_value_into_the_command_and_needs_both() {
    let given = Arguments {
        secret: Some("gluetun:wireguard-key".to_owned()),
        value: Some(Handed(ENTERED.to_owned())),
        ..Arguments::default()
    };
    assert_eq!(
        named("settings-secret", given.clone()),
        Ok(Command::Settings(Settling::Secret {
            secret: "gluetun:wireguard-key".to_owned(),
            value: lemonfiber_core::app::Entered::new(ENTERED.to_owned()),
        }))
    );
    assert!(!format!("{given:?}").contains(ENTERED));
    let missing = |argument: &str| {
        Err(Refused::Missing {
            action: "settings-secret".to_owned(),
            argument: argument.to_owned(),
        })
    };
    assert_eq!(
        named(
            "settings-secret",
            Arguments {
                value: Some(Handed(ENTERED.to_owned())),
                ..Arguments::default()
            }
        ),
        missing("secret")
    );
    assert_eq!(
        named(
            "settings-secret",
            Arguments {
                secret: Some("gluetun:wireguard-key".to_owned()),
                ..Arguments::default()
            }
        ),
        missing("value")
    );
}

/// A secret's value is read from the request's body alone: the operator asking with a
/// query is refused before it is read, and the answer carries nothing the query held.
#[tokio::test]
async fn a_secret_entered_with_a_query_is_refused_before_it_is_read() {
    for caller in [Caller::Machine, Caller::Operator] {
        let (status, said) = answered(
            world("queried"),
            caller.clone(),
            "POST",
            "/api/actions/settings-secret?value=an-entered-key-value",
            r#"{"secret":"gluetun:wireguard-key"}"#,
        )
        .await;
        assert_eq!(status, 400, "{caller:?}: {said}");
        assert!(!said.to_string().contains(ENTERED), "{caller:?}: {said}");
    }
}

/// Every property name anywhere in a schema, its definitions included.
fn properties(schema: &serde_json::Value, found: &mut Vec<String>) {
    match schema {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::Object(named)) = map.get("properties") {
                found.extend(named.keys().cloned());
            }
            map.values().for_each(|inner| properties(inner, found));
        }
        serde_json::Value::Array(items) => items.iter().for_each(|inner| properties(inner, found)),
        _ => {}
    }
}

#[test]
fn no_value_field_exists_anywhere_in_a_secrets_schema() {
    let generated = serde_json::to_value(schemars::schema_for!(lemonfiber_core::model::SecretRead))
        .unwrap_or_default();
    let committed = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contract/web-api/defs/SecretRead.json"
    ))
    .ok()
    .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
    .unwrap_or_default();
    for schema in [generated, committed] {
        let mut found = Vec::new();
        properties(&schema, &mut found);
        assert!(
            found.contains(&"held".to_owned()),
            "the schema was read: {found:?}"
        );
        assert!(!found.contains(&"value".to_owned()), "{found:?}");
    }
    let entered =
        serde_json::to_value(schemars::schema_for!(lemonfiber_core::model::SecretEntered))
            .unwrap_or_default();
    let mut found = Vec::new();
    properties(&entered, &mut found);
    assert!(found.contains(&"held".to_owned()), "{found:?}");
    assert!(!found.contains(&"value".to_owned()), "{found:?}");
}

/// Every file beneath `at`, with what it holds.
fn everything(at: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut found = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(everything(&path));
        } else {
            found.insert(path.clone(), std::fs::read(&path).unwrap_or_default());
        }
    }
    found
}

/// A run whose settings file holds a value, the file, and the directory it is all kept in.
fn holding_settings(named: &str) -> (Ctx, std::path::PathBuf, std::path::PathBuf) {
    let ctx = world(named);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let written = std::fs::write(&env, "LEMONFIBER_EXPLANATIONS=on\nTZ=Europe/Amsterdam\n");
    assert!(written.is_ok(), "{written:?}");
    let config = env.parent().unwrap_or(&env);
    let at = config.parent().unwrap_or(config).to_path_buf();
    (ctx, env, at)
}

/// What `said` tells at `path`, null where it holds nothing there.
fn told<'a>(said: &'a serde_json::Value, path: &str) -> &'a serde_json::Value {
    static NOTHING: serde_json::Value = serde_json::Value::Null;
    said.pointer(path).unwrap_or(&NOTHING)
}

/// Every setting lemonfiber or the stack reads, asked for without the yes, by the operator
/// however they are known: each answers its review, and no file is written or changed beyond
/// what reading them leaves.
#[tokio::test]
async fn a_change_nobody_said_yes_to_leaves_every_file_as_it_was() {
    let (ctx, _, at) = holding_settings("unconfirmed");
    let read = dispatch(Command::ConfigShow, &ctx).await;
    assert!(read.is_ok(), "{read:?}");
    let before = everything(&at);
    assert!(!before.is_empty());
    let every: std::collections::BTreeSet<&str> = lemonfiber_core::config::SETTINGS
        .iter()
        .copied()
        .chain(lemonfiber_core::config::read_by_the_stack())
        .collect();
    let mut offered = 0;
    for key in every {
        for caller in [Caller::Machine, Caller::Operator] {
            let asked = serde_json::json!({ "key": key, "value": "1", "wait": true });
            let (status, said) = changing(&ctx, caller, &asked).await;
            if told(&said, "/kind") == "config" {
                let review = told(&said, "/data/review");
                let stance = told(review, "/stance").as_str().unwrap_or_default();
                assert_eq!(status, 200, "{key}: {said}");
                assert!(["pending", "blocked"].contains(&stance), "{key}: {said}");
                assert_eq!(
                    told(review, "/offer").is_string(),
                    stance == "pending",
                    "{key}: {said}"
                );
                offered += usize::from(stance == "pending");
            } else {
                let taken = lemonfiber_core::error::codes::setting::TAKEN_ELSEWHERE.as_str();
                assert_eq!(told(&said, "/data/code"), taken, "{key}: {said}");
            }
            assert_eq!(everything(&at), before, "{key}");
        }
    }
    assert!(offered > 20, "{offered}");
}

/// What a change of a setting over the web was answered, asked for by `caller` with `given`.
async fn changing(
    ctx: &Ctx,
    caller: Caller,
    given: &serde_json::Value,
) -> (u16, serde_json::Value) {
    let path = "/api/actions/config-set";
    answered(ctx.clone(), caller, "POST", path, &given.to_string()).await
}

/// The offer a review carried, sent back, is the only yes: a bare confirmation is refused, a
/// rehearsal writes nothing with it, and one given for another change is answered with the
/// review anew.
#[tokio::test]
async fn a_change_is_written_once_the_offer_of_its_review_is_sent_back() {
    let (ctx, env, _) = holding_settings("offered");
    let key = "LEMONFIBER_EXPLANATIONS";
    let held = |value: &str| {
        std::fs::read_to_string(&env).is_ok_and(|text| text.contains(&format!("{key}={value}")))
    };
    let asking = |more: serde_json::Value| {
        let mut asked = serde_json::json!({ "key": key, "value": "off" });
        if let (Some(asked), Some(more)) = (asked.as_object_mut(), more.as_object()) {
            asked.extend(more.clone());
        }
        asked
    };
    let (_, read) = changing(&ctx, Caller::Operator, &asking(serde_json::json!({}))).await;
    let review = told(&read, "/data/review");
    let offer = told(review, "/offer")
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert_eq!(
        told(review, "/findings/stops"),
        &serde_json::json!([]),
        "{read}"
    );
    assert_eq!(
        told(review, "/findings/restarts"),
        &serde_json::json!([]),
        "{read}"
    );
    assert!(!offer.is_empty() && held("on"), "{read}");

    let bare = asking(serde_json::json!({ "confirm": true }));
    let (status, said) = changing(&ctx, Caller::Operator, &bare).await;
    assert!(status == 400 && held("on"), "{status}: {said}");
    assert!(said.to_string().contains("`offer`"), "{said}");

    for more in [
        serde_json::json!({ "offer": "00000000" }),
        serde_json::json!({ "offer": offer, "dry_run": true, "wait": true }),
    ] {
        let (status, said) = changing(&ctx, Caller::Operator, &asking(more)).await;
        assert_eq!(status, 200, "{said}");
        assert_eq!(told(&said, "/data/review/stance"), "pending", "{said}");
        assert_eq!(told(&said, "/data/review/offer"), offer.as_str(), "{said}");
        assert!(held("on"), "{said}");
    }

    let agreed = asking(serde_json::json!({ "offer": offer }));
    let (status, said) = changing(&ctx, Caller::Operator, &agreed).await;
    assert_eq!(status, 200, "{said}");
    assert_eq!(told(&said, "/data/review/stance"), "applied", "{said}");
    assert!(told(&said, "/data/review/offer").is_null(), "{said}");
    assert!(held("off"), "{said}");
}

/// A credential its service refuses, or that nothing answers for, is not written however it is
/// agreed to: the offer that stands goes as far as the service, the credential in force stays,
/// and the answer says why without either value.
#[tokio::test]
async fn a_credential_no_service_accepts_is_not_written_with_the_offer_that_stands() {
    for (named, answers, said_so) in [
        (
            "credential-refused",
            Fake::always(Answer::reply(401, "")),
            "the service refused the replacement",
        ),
        (
            "credential-unproven",
            Fake::silent(),
            "the replacement could not be proven",
        ),
    ] {
        let (ctx, env, at) = holding_settings(named);
        let written = std::fs::write(
            &env,
            "INDEXER_URL=https://indexer.example/api\nINDEXER_APIKEY=k3pt-in-force\n",
        );
        assert!(written.is_ok(), "{written:?}");
        let ctx = ctx.with_http(answers.clone());
        let asked = serde_json::json!({ "key": "INDEXER_APIKEY", "value": "m1styped" });

        let (status, read) = changing(&ctx, Caller::Operator, &asked).await;
        let offer = told(&read, "/data/review/offer");
        assert_eq!(status, 200, "{named}: {read}");
        assert!(offer.is_string(), "{named}: {read}");
        assert!(
            !answers.asked_for("indexer.example"),
            "{named}: a review asked the service"
        );
        let before = everything(&at);

        let agreed = serde_json::json!({
            "key": "INDEXER_APIKEY", "value": "m1styped", "offer": offer,
        });
        let (status, said) = changing(&ctx, Caller::Operator, &agreed).await;
        let review = told(&said, "/data/review");
        assert_eq!(status, 200, "{named}: {said}");
        assert_eq!(told(review, "/stance"), "blocked", "{named}: {said}");
        assert!(told(review, "/offer").is_null(), "{named}: {said}");
        let why = told(review, "/refusal").to_string();
        assert!(
            why.contains(said_so) && why.contains("the one in force was kept"),
            "{named}: {said}"
        );
        assert!(
            answers.asked_for("indexer.example"),
            "{named}: the service was never asked"
        );
        for value in ["k3pt-in-force", "m1styped"] {
            assert!(!read.to_string().contains(value), "{named}: {read}");
            assert!(!said.to_string().contains(value), "{named}: {said}");
        }
        assert_eq!(everything(&at), before, "{named}");
    }
}

/// Each write refuses a name the other takes, saying which command takes it, and changes
/// nothing: the settings write a `LEMONFIBER_*` key the configuration owns, and the
/// configuration write the one core setting.
#[tokio::test]
async fn each_write_refuses_a_name_the_other_takes_naming_the_command_that_does() {
    let device_key_apps = lemonfiber_core::device_keys::identity::SETTING;
    for (action, given, name, other) in [
        (
            "settings-set",
            Arguments {
                values: [("LEMONFIBER_QUIET_HOURS".to_owned(), "22-07".to_owned())].into(),
                ..Arguments::default()
            },
            "LEMONFIBER_QUIET_HOURS",
            "lemonfiber config set",
        ),
        (
            "config-set",
            Arguments {
                key: Some(device_key_apps.to_owned()),
                value: Some(Handed("ios:TEAM.app".to_owned())),
                ..Arguments::default()
            },
            device_key_apps,
            "lemonfiber settings set",
        ),
    ] {
        let ctx = world(action);
        let Ok(command) = named(action, given) else {
            unreachable!("{action} names its setting and value");
        };
        let refused = dispatch(command, &ctx).await.err();

        assert!(
            refused.as_ref().is_some_and(|problem| problem.code
                == lemonfiber_error::codes::setting::TAKEN_ELSEWHERE
                && problem.summary == format!("{name} is written with {other}")),
            "{action}: {refused:?}"
        );
        let env = ctx.settings.env_file.clone().unwrap_or_default();
        assert!(
            std::fs::read_to_string(&env).map_or(true, |text| !text.contains(name)),
            "{action}"
        );
    }
}

/// A secret is entered over the whole surface only by a request from this surface: one
/// naming another address, or sent from another page, carrying the operator's own token,
/// is refused by the guard before the action is read, and no answer carries the value.
#[tokio::test]
async fn a_secret_entered_from_another_address_or_page_is_refused_before_it_is_read() {
    use lemonfiber_api::guard::TOKEN_HEADER;
    use lemonfiber_api::refusal::Refusal;
    let (router, token) =
        crate::what_a_push_endpoint_is::housed("settings-secret-guard", Chance::turning(1));
    let (_, path, body) = ASKED[3];
    let host = |at: &str| ("host", at.to_owned());
    let asking = |pairs: Vec<(&'static str, String)>| {
        let router = router.clone();
        let mut carrying = vec![(TOKEN_HEADER, token.clone())];
        carrying.extend(pairs);
        async move { crate::door::asked(router, "POST", path, &carrying, body).await }
    };
    let elsewhere = Refusal::Elsewhere.code();
    for pairs in [
        vec![host("example.com:8471")],
        vec![
            host("127.0.0.1:8471"),
            ("origin", "http://elsewhere.example:8471".to_owned()),
        ],
        Vec::new(),
    ] {
        let answer = asking(pairs.clone()).await;
        assert_eq!(answer.status, 403, "{pairs:?}: {}", answer.body);
        assert!(
            answer.body.contains(elsewhere.as_str()),
            "{pairs:?}: {}",
            answer.body
        );
        assert!(!answer.body.contains(ENTERED), "{pairs:?}");
    }
    let here = asking(crate::door::from_here()).await;
    assert!(!here.body.contains(elsewhere.as_str()), "{}", here.body);
    assert!(
        !here.body.contains(Refusal::NotAdmitted.code().as_str()),
        "{}",
        here.body
    );
    assert!(!here.body.contains(ENTERED), "{}", here.body);
}
