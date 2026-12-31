//! What installing, updating and removing a plugin mean over the web.
//!
//! Each takes what its command takes, and its yes is the offer its reading printed: a
//! request with no offer is the reading, one answering the offer acts, and a bare
//! `confirm` is no yes at all. Each is work that reaches the container engine, so each
//! is answered with a job's name, and the name is redeemed for the `plugins` envelope
//! or for the refusal at the status its code is listed with.

use std::sync::Arc;
use std::time::Duration;

use axum::body::to_bytes;
use axum::http::header;
use axum::Extension;
use lemonfiber_api::actions::{self, named, Arguments, Handed, Refused};
use lemonfiber_api::admission::Caller;
use lemonfiber_api::events::live::Live;
use lemonfiber_api::guard::Token;
use lemonfiber_api::jobs::{Jobs, Standing};
use lemonfiber_api::router::Serving;
use lemonfiber_core::app::plugins::{Asked, Consent};
use lemonfiber_core::app::{Command, Ctx};
use lemonfiber_core::config::Settings;
use lemonfiber_core::plugin::Source;
use lemonfiber_core::ports::http::PROBLEM;
use lemonfiber_core::ports::service::{Routing, Tls};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::{Chance, Stopped};
use lemonfiber_testing::adapted::{answered, installed_from, taken, Adapted};

/// A plugin with nothing to prove and nothing to claim, as one lands on a disk.
const MANIFEST: &str = r#"
schema_version = 1

[plugin]
id          = "kavita"
name        = "Kavita"
version     = "1.0.0"
description = "Reads comics in a browser"
without_it  = "Comics stay folders of images"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "kavita"
name        = "Kavita"
image       = "example.invalid/kavita"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
port        = 5000
bind        = "lan"
criticality = "enhancing"
"#;

/// A run over the stack this repository carries, keeping its settings and a plugin's
/// source under `named`.
fn world(named: &str) -> (Ctx, std::path::PathBuf) {
    let at_scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("plugin-{named}"));
    let at = at_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::create_dir_all(at.join("config"));
    let _ = std::fs::create_dir_all(at.join("source"));
    let _ = std::fs::write(at.join("source").join("plugin.toml"), MANIFEST);
    let ctx = lemonfiber_testing::a_context()
        .holding(at_scratch)
        .settings(Settings {
            env_file: Some(at.join("config").join(".env")),
            stack_dir: Some(at.join("data").join("stack")),
            ..Settings::default()
        })
        .build()
        .with_random(Arc::new(Chance::cycling()));
    (ctx, at)
}

/// What one action was answered with straight away, and what its job came to: the
/// envelope and the status it was redeemed at.
async fn redeemed(ctx: Ctx, action: &str, body: &str) -> (u16, serde_json::Value, u16) {
    let Some(token) = Token::mint(&Chance::cycling()) else {
        unreachable!("cycling letters always supply bytes");
    };
    let jobs = Jobs::default();
    let router = actions::routes()
        .with_state({
            let ctx: Arc<lemonfiber_core::app::Ctx> = Arc::new(ctx);
            Serving {
                own: crate::own(&ctx),
                ctx,
                token: Arc::new(token),
                bound: lemonfiber_api::guard::Binding::here(8475),
                jobs: jobs.clone(),
                live: Arc::new(Live::opening(Stopped::at(0))),
                kept: Arc::default(),
                answered: Arc::default(),
            }
        })
        .layer(Extension(Caller::Machine));
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(format!("/api/actions/{action}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(body.to_owned()));
    let Ok(request) = request else {
        unreachable!("a request built from values that are already headers cannot fail");
    };
    let Some(response) = tower::ServiceExt::oneshot(router, request).await.ok() else {
        unreachable!("the router is infallible; its handlers answer rather than fail");
    };
    let accepted = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    let started: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let job = field(&started, "/data/job")
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let (envelope, status) = match settled(&jobs, &job).await {
        Some(Standing::Done(envelope)) => (envelope, 200),
        Some(Standing::Failed(envelope, status)) => (envelope, status.as_u16()),
        other => (format!("{other:?}"), 0),
    };
    (
        accepted,
        serde_json::from_str(&envelope).unwrap_or_default(),
        status,
    )
}

/// Where a job got to, once it has had the chance to get anywhere.
async fn settled(jobs: &Jobs, job: &str) -> Option<Standing> {
    for _ in 0..400 {
        match jobs
            .about(job, &Caller::Machine)
            .await
            .map(|work| work.standing)
        {
            Some(Standing::Running) | None => {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            settled => return settled,
        }
    }
    jobs.about(job, &Caller::Machine)
        .await
        .map(|work| work.standing)
}

/// The value at `pointer` in an answer, or null where there is none.
fn field(answer: &serde_json::Value, pointer: &str) -> serde_json::Value {
    answer.pointer(pointer).cloned().unwrap_or_default()
}

/// The yes an action carries: the offer, and the values approved beside it.
fn consent(offer: &str, approved: &[&str]) -> Consent {
    Consent {
        agreement: Some(offer.to_owned()),
        approved: approved.iter().map(|pair| (*pair).to_owned()).collect(),
        declined: Vec::new(),
        inputs: lemonfiber_core::app::plugins::Inputs::default(),
    }
}

#[test]
fn each_act_carries_what_its_command_takes() {
    let offer = "1a2b3c4d-5e6f7a8b";
    let approval = "token@metadata.example.org";
    let signer = lemonfiber_core::plugin::Signer::Identity {
        issuer: "https://token.actions.githubusercontent.com".to_owned(),
        subject: "https://example.org/kavita/.github/workflows/release.yml@refs/tags/v2".to_owned(),
        repository: "https://example.org/kavita".to_owned(),
    };
    let install = Arguments {
        source: Some("./plugins/kavita".to_owned()),
        signers: vec![signer.clone()],
        offer: Some(offer.to_owned()),
        approved: vec![approval.to_owned()],
        ..Arguments::default()
    };
    assert_eq!(
        named("plugin-install", install),
        Ok(Command::Plugins(Asked::Install {
            signers: vec![signer.clone()],
            source: Source::named("./plugins/kavita"),
            consent: consent(offer, &[approval]),
        }))
    );
    let update = Arguments {
        plugin: Some("kavita".to_owned()),
        source: Some("https://example.org/kavita.git@v2".to_owned()),
        signers: vec![signer.clone()],
        offer: Some(offer.to_owned()),
        approved: vec![approval.to_owned()],
        ..Arguments::default()
    };
    assert_eq!(
        named("plugin-update", update),
        Ok(Command::Plugins(Asked::Update {
            signers: vec![signer],
            plugin: "kavita".to_owned(),
            source: Source::named("https://example.org/kavita.git@v2"),
            consent: consent(offer, &[approval]),
        }))
    );
    let remove = Arguments {
        plugin: Some("kavita".to_owned()),
        offer: Some(offer.to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        named("plugin-remove", remove.clone()),
        Ok(Command::Plugins(Asked::Remove {
            plugin: "kavita".to_owned(),
            consent: consent(offer, &[]),
        }))
    );
    assert_eq!(
        named("plugin-prove", remove.clone()),
        Ok(Command::Plugins(Asked::Prove {
            plugin: "kavita".to_owned(),
            consent: consent(offer, &[]),
        }))
    );
    let run = Arguments {
        recipe: Some("rescan".to_owned()),
        approved: vec![approval.to_owned()],
        ..remove
    };
    assert_eq!(
        named("plugin-run", run),
        Ok(Command::Plugins(Asked::Run {
            plugin: "kavita".to_owned(),
            recipe: "rescan".to_owned(),
            consent: consent(offer, &[approval]),
        }))
    );
}

#[test]
fn an_offer_left_blank_is_the_reading() {
    let given = Arguments {
        plugin: Some("kavita".to_owned()),
        offer: Some("  ".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        named("plugin-remove", given),
        Ok(Command::Plugins(Asked::Remove {
            plugin: "kavita".to_owned(),
            consent: Consent::default(),
        }))
    );
}

#[test]
fn an_act_missing_its_subject_is_refused_by_name() {
    let missing = |action: &str, given: Arguments, argument: &str| {
        assert_eq!(
            named(action, given),
            Err(Refused::Missing {
                action: action.to_owned(),
                argument: argument.to_owned(),
            }),
            "{action}"
        );
    };
    missing("plugin-install", Arguments::default(), "source");
    missing(
        "plugin-install",
        Arguments {
            source: Some(" ".to_owned()),
            ..Arguments::default()
        },
        "source",
    );
    missing(
        "plugin-update",
        Arguments {
            source: Some("./plugins/kavita".to_owned()),
            ..Arguments::default()
        },
        "plugin",
    );
    missing(
        "plugin-update",
        Arguments {
            plugin: Some("kavita".to_owned()),
            ..Arguments::default()
        },
        "source",
    );
    missing("plugin-remove", Arguments::default(), "plugin");
    missing("plugin-prove", Arguments::default(), "plugin");
    missing(
        "plugin-run",
        Arguments {
            recipe: Some("rescan".to_owned()),
            ..Arguments::default()
        },
        "plugin",
    );
    missing(
        "plugin-run",
        Arguments {
            plugin: Some("kavita".to_owned()),
            ..Arguments::default()
        },
        "recipe",
    );
}

/// A bare `confirm` is no yes to any of the three, an approval is no part of a removal,
/// which sends nothing, and an install is named by its source rather than by a plugin.
#[test]
fn what_an_act_does_not_take_is_refused_by_name() {
    let unwanted = |action: &str, given: Arguments, argument: &str| {
        assert_eq!(
            named(action, given),
            Err(Refused::Unwanted {
                action: action.to_owned(),
                argument: argument.to_owned(),
            }),
            "{action}"
        );
    };
    for (action, plugin, source) in [
        ("plugin-install", None, Some("./plugins/kavita")),
        ("plugin-update", Some("kavita"), Some("./plugins/kavita")),
        ("plugin-remove", Some("kavita"), None),
    ] {
        let given = Arguments {
            plugin: plugin.map(str::to_owned),
            source: source.map(str::to_owned),
            confirm: true,
            ..Arguments::default()
        };
        unwanted(action, given, "confirm");
    }
    unwanted(
        "plugin-remove",
        Arguments {
            plugin: Some("kavita".to_owned()),
            approved: vec!["token@metadata.example.org".to_owned()],
            ..Arguments::default()
        },
        "approved",
    );
    unwanted(
        "plugin-install",
        Arguments {
            plugin: Some("kavita".to_owned()),
            source: Some("./plugins/kavita".to_owned()),
            ..Arguments::default()
        },
        "plugin",
    );
    unwanted(
        "plugin-remove",
        Arguments {
            plugin: Some("kavita".to_owned()),
            signers: vec![lemonfiber_core::plugin::Signer::Pem {
                pem: "-----BEGIN PUBLIC KEY-----".to_owned(),
            }],
            ..Arguments::default()
        },
        "signers",
    );
}

#[tokio::test]
async fn an_install_is_read_as_a_job_and_writes_nothing() {
    let (ctx, at) = world("read");
    let source = at.join("source");
    let asked = format!(r#"{{"source":"{}"}}"#, source.display());
    let (accepted, reading, status) = redeemed(ctx, "plugin-install", &asked).await;
    assert_eq!(accepted, 202);
    assert_eq!(status, 200, "{reading}");
    assert_eq!(field(&reading, "/kind"), "plugins");
    assert_eq!(field(&reading, "/data/install/recorded"), false);
    assert_eq!(
        field(&reading, "/data/install/would/recipes"),
        serde_json::json!([])
    );
    assert!(field(&reading, "/data/agreement").is_string(), "{reading}");
    assert!(
        !at.join("data").join("stack").exists(),
        "a reading wrote nothing"
    );
}

#[tokio::test]
async fn an_answer_to_a_reading_that_moved_is_refused_at_the_status_a_client_rereads_on() {
    let (ctx, at) = world("moved");
    let source = at.join("source");
    let answered = format!(
        r#"{{"source":"{}","offer":"00000000-00000000-00000000-00000000"}}"#,
        source.display()
    );
    let (_, refused, status) = redeemed(ctx, "plugin-install", &answered).await;
    assert_eq!(status, 400, "{refused}");
    assert_eq!(field(&refused, "/data/code"), "PLUGIN-25");
    assert!(!at.join("data").join("stack").exists());
}

#[tokio::test]
async fn removing_what_is_not_installed_is_refused_as_something_named_that_is_not_there() {
    let (ctx, _) = world("absent");
    let (accepted, refused, status) =
        redeemed(ctx, "plugin-remove", r#"{"plugin":"kavita"}"#).await;
    assert_eq!(accepted, 202);
    assert_eq!(status, 404, "{refused}");
    assert_eq!(field(&refused, "/data/code"), "PLUGIN-10");
}

/// The stack's proxy, asked through the adapter in front of it.
const PROXY: Adapted = Adapted {
    plugin: "caddy",
    adapter: "caddy-adapter",
    port: lemonfiber_testing::adapted::PORT,
};

/// `ctx` with its proxy answering what it serves with `serves`, and taking every table.
fn served(ctx: &Ctx, serves: Answer) -> Ctx {
    ctx.clone().with_http(Fake::by_path(vec![
        (PROXY.at("proxy.front", 1, "routing"), serves),
        (PROXY.at("proxy.front", 1, "apply"), taken()),
    ]))
}

/// What removing `plugin` on the offer its own reading printed was answered with.
async fn removed(ctx: &Ctx, plugin: &str) -> (serde_json::Value, u16) {
    let asked = format!(r#"{{"plugin":"{plugin}"}}"#);
    let (_, reading, status) = redeemed(ctx.clone(), "plugin-remove", &asked).await;
    assert_eq!(status, 200, "{reading}");
    let offer = field(&reading, "/data/agreement");
    let answered = format!(r#"{{"plugin":"{plugin}","offer":{offer}}}"#);
    let (_, removed, status) = redeemed(ctx.clone(), "plugin-remove", &answered).await;
    (removed, status)
}

/// The answer to a removal names the address the proxy may serve still, where somebody
/// changed the proxy's configuration after lemonfiber had it serve that address.
#[tokio::test]
async fn a_removal_answers_with_the_address_a_changed_proxy_may_serve_still() {
    let (ctx, _) = world("open-address");
    let ctx = PROXY.asking(ctx);
    PROXY.recorded(&ctx);
    for id in ["kavita", "mylar"] {
        let Some(plugin) = installed_from(&MANIFEST.replace("kavita", id)) else {
            unreachable!("the manifest here is one its own parser reads");
        };
        PROXY.moved_in_as(&ctx, plugin);
    }
    let none = answered(&Routing {
        tls: Tls::Automatic,
        routes: Vec::new(),
    });
    let (first, status) = removed(&served(&ctx, none), "mylar").await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(field(&first, "/data/removal/removed"), true);
    assert!(!first.to_string().contains("kavita.home.local"), "{first}");

    let said = r#"{"type":"disallowed","detail":"caddy.json was changed."}"#;
    let changed = Answer::served(400, PROBLEM, said.to_owned());
    let (gone, status) = removed(&served(&ctx, changed), "kavita").await;

    assert_eq!(status, 200, "{gone}");
    assert_eq!(field(&gone, "/data/removal/removed"), true);
    let open = field(&gone, "/data/unsettled")
        .as_array()
        .into_iter()
        .flatten()
        .filter(|step| field(step, "/step") == "The proxy's routes")
        .map(|step| (field(step, "/kept"), step.to_string()))
        .collect::<Vec<_>>();
    assert!(
        matches!(open.as_slice(), [(serde_json::Value::Null, step)]
            if step.contains("caddy.json was changed.") && step.contains("kavita.home.local")),
        "{gone}"
    );
}

/// A value for a recipe's input is carried by its name, and one written without its `=`
/// is refused without what was written being repeated, since it may be a secret.
#[test]
fn a_value_for_a_recipe_is_carried_by_name_and_a_malformed_one_refused_unrepeated() {
    let install = |inputs: &[&str]| Arguments {
        source: Some("./plugins/kavita".to_owned()),
        inputs: inputs.iter().map(|one| Handed((*one).to_owned())).collect(),
        ..Arguments::default()
    };
    let carried = match named("plugin-install", install(&["claim=a=b"])) {
        Ok(Command::Plugins(Asked::Install { consent, .. })) => consent.inputs.values().clone(),
        _ => std::collections::BTreeMap::new(),
    };
    assert_eq!(
        carried,
        std::collections::BTreeMap::from([("claim".to_owned(), "a=b".to_owned())])
    );
    let refused = named("plugin-install", install(&["claim=1", "s3cret"])).err();
    assert!(
        matches!(&refused, Some(Refused::Unrecognised { argument, offered })
            if argument == "inputs" && !offered.contains("s3cret")),
        "{refused:?}"
    );
}
