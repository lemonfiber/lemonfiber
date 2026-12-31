use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::{filling, reached};
use crate::app::Ctx;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::{a_context, a_placed, Reporting};

const ADAPTER: &str = "plex-adapter";

/// A stack directory holding `key` beside the adapter's configuration, and a context
/// whose engine publishes the adapter as `published` and whose transport answers
/// `answer`.
fn keyed(
    tag: &str,
    key: Option<&str>,
    published: &[(&str, &str, u16)],
) -> (Scratch, Ctx, Arc<Fake>) {
    let stack = Scratch::new(&format!("reaching-{tag}"));
    if let Some(key) = key {
        let at = crate::plugin::key_file(&stack, ADAPTER);
        let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
        let _ = std::fs::write(&at, key);
    }
    let engine =
        Reporting::holding(&[ADAPTER], Lifecycle::Running, Health::Healthy).publishing(published);
    let fake = Fake::always(Answer::reply(
        200,
        r#"{"speaks":["media.serve@1"],"upstream":"a media server","releases":[]}"#,
    ));
    let ctx = a_context()
        .engine(Arc::new(engine))
        .build()
        .with_http(fake.clone());
    (stack, ctx, fake)
}

fn speaking(listens: Option<u16>) -> crate::plugin::Placed {
    crate::plugin::Placed {
        speaks: vec!["media.serve@1".to_owned()],
        ..a_placed(ADAPTER, &[], listens)
    }
}

#[tokio::test]
async fn an_adapter_is_asked_on_loopback_at_its_published_port_under_its_key() {
    let (stack, ctx, fake) = keyed(
        "reached",
        Some("the-key\n"),
        &[(ADAPTER, "127.0.0.1", 8080)],
    );
    let adapter = reached(&ctx, &stack, &speaking(Some(8080))).await;
    let about = match adapter {
        Ok(adapter) => adapter.about().await.ok(),
        Err(why) => unreachable!("{why}"),
    };
    assert_eq!(
        about.map(|about| about.speaks),
        Some(vec!["media.serve@1".to_owned()])
    );
    let request = fake.request();
    assert_eq!(
        request.as_ref().map(|request| request.url.as_str()),
        Some("http://127.0.0.1:8080/lemonfiber/adapter/v1/about")
    );
    assert!(request.is_some_and(|request| request
        .headers
        .contains(&("Authorization".to_owned(), "Bearer the-key".to_owned()))));
}

/// A machine whose engine runs the adapter publishing nothing beside `<adapter>-fence`
/// publishing its contract port, on which `services` are installed, and its transport.
fn behind_a_fence(tag: &str, services: &[&str]) -> (Scratch, Ctx, Arc<Fake>) {
    let fence = crate::fence::of(ADAPTER);
    let (stack, _, fake) = keyed(tag, Some("the-key\n"), &[]);
    let engine = Reporting::holding(&[ADAPTER, &fence], Lifecycle::Running, Health::Healthy)
        .publishing(&[(&fence, "127.0.0.1", 8080)]);
    let mut ctx = a_context()
        .over(crate::test_support::embedded())
        .engine(Arc::new(engine))
        .build()
        .with_http(fake.clone());
    ctx.settings.env_file = Some(stack.join(".env"));
    let mut register = crate::plugin::Register::empty();
    for service in services {
        let placed = a_placed(service, &[], Some(8080));
        let _ = register.record(crate::test_support::an_installed(service, vec![placed]));
    }
    let _ = std::fs::write(
        stack.join(crate::config::paths::PLUGINS),
        register.to_json().unwrap_or_default(),
    );
    (stack, ctx, fake)
}

#[tokio::test]
async fn an_adapter_behind_a_fence_answers_its_contract_where_the_fence_publishes_it() {
    let (stack, ctx, fake) = behind_a_fence("fenced", &[ADAPTER]);

    let about = match reached(&ctx, &stack, &speaking(Some(8080))).await {
        Ok(adapter) => adapter.about().await.ok(),
        Err(why) => unreachable!("{why}"),
    };

    assert_eq!(
        about.map(|about| about.speaks),
        Some(vec!["media.serve@1".to_owned()])
    );
    assert!(fake.request().is_some_and(|request| {
        request.url == "http://127.0.0.1:8080/lemonfiber/adapter/v1/about"
            && request
                .headers
                .contains(&("Authorization".to_owned(), "Bearer the-key".to_owned()))
    }));
}

/// A service holding the id an adapter's fence would run under is no fence of it, and is
/// never sent its key.
#[tokio::test]
async fn an_adapter_is_not_asked_at_a_service_holding_its_fences_id() {
    let fence = crate::fence::of(ADAPTER);
    let (stack, ctx, fake) = behind_a_fence("fence-taken", &[ADAPTER, &fence]);

    let refused = reached(&ctx, &stack, &speaking(Some(8080))).await.err();

    assert!(
        refused
            .as_deref()
            .is_some_and(|why| why.contains("publishes no port")),
        "{refused:?}"
    );
    assert!(fake.request().is_none());
}

#[tokio::test]
async fn an_adapter_that_cannot_be_reached_says_what_is_missing() {
    for (tag, key, published, listens, says) in [
        (
            "no-port",
            Some("k"),
            vec![(ADAPTER, "127.0.0.1", 8080)],
            None,
            "says no port",
        ),
        (
            "no-key",
            None,
            vec![(ADAPTER, "127.0.0.1", 8080)],
            Some(8080),
            "holds no key",
        ),
        (
            "blank-key",
            Some("  \n"),
            vec![(ADAPTER, "127.0.0.1", 8080)],
            Some(8080),
            "holds no key",
        ),
        (
            "on-the-lan",
            Some("k"),
            vec![(ADAPTER, "0.0.0.0", 8080)],
            Some(8080),
            "publishes no port",
        ),
        (
            "unpublished",
            Some("k"),
            Vec::new(),
            Some(8080),
            "publishes no port",
        ),
    ] {
        let (stack, ctx, _) = keyed(tag, key, &published);
        let refused = reached(&ctx, &stack, &speaking(listens)).await.err();
        assert!(
            refused.as_deref().is_some_and(|why| why.contains(says)),
            "{tag}: {refused:?}"
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_key_that_is_not_a_plain_file_is_not_read() {
    let (stack, ctx, _) = keyed("linked-key", None, &[(ADAPTER, "127.0.0.1", 8080)]);
    let at = crate::plugin::key_file(&stack, ADAPTER);
    let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
    let _ = std::os::unix::fs::symlink("/etc/hosts", &at);
    let refused = reached(&ctx, &stack, &speaking(Some(8080))).await.err();
    assert!(
        refused
            .as_deref()
            .is_some_and(|why| why.contains("not a plain file")),
        "{refused:?}"
    );
}

#[tokio::test]
async fn an_engine_that_will_not_list_is_said() {
    let (stack, _, _) = keyed("engine-down", Some("k"), &[]);
    let ctx = a_context().engine(Arc::new(Reporting::absent())).build();
    let refused = reached(&ctx, &stack, &speaking(Some(8080))).await.err();
    assert!(
        refused
            .as_deref()
            .is_some_and(|why| why.contains("would not say")),
        "{refused:?}"
    );
}

/// The adapter as the service filling a capability, configured beneath `stack` where one
/// is given.
fn filler(stack: Option<&std::path::Path>) -> crate::wiring::Filler {
    crate::wiring::Filler {
        minted: None,
        account: Vec::new(),
        granted: Vec::new(),
        id: ADAPTER.to_owned(),
        name: ADAPTER.to_owned(),
        origin: crate::origin::Origin::Plugin {
            named: "plex".to_owned(),
        },
        address: Some(crate::wiring::Address {
            host: ADAPTER.to_owned(),
            port: 8080,
        }),
        published: None,
        contract: Some(8080),
        confined_to: stack.map(|stack| {
            crate::plugin::key_file(stack, ADAPTER)
                .parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_default()
        }),
        config_at: None,
        media_types: Vec::new(),
        provides: vec!["media.serve".to_owned()],
        contracts: vec!["media.serve@1".to_owned()],
        first_party: false,
        majors: Vec::new(),
        fronts: None,
        inside: None,
        rehearsal: None,
        upstream: std::collections::BTreeMap::new(),
        accounts: None,
        accounts_at: None,
        native: None,
        replaces: None,
        via: None,
        fenced: false,
        installed_at: None,
    }
}

#[tokio::test]
async fn the_service_filling_a_capability_is_asked_beside_its_configuration() {
    let (stack, ctx, fake) = keyed("filling", Some("the-key"), &[(ADAPTER, "127.0.0.1", 8080)]);
    let about = match filling(&ctx, &filler(Some(&stack))).await {
        Ok(adapter) => adapter.about().await.ok(),
        Err(why) => unreachable!("{why}"),
    };
    assert!(about.is_some());
    assert!(fake.request().is_some_and(|request| request
        .headers
        .contains(&("Authorization".to_owned(), "Bearer the-key".to_owned()))));

    let unwritten = filling(&ctx, &filler(None)).await;
    assert!(
        unwritten
            .as_ref()
            .is_err_and(|why| why.contains("no configuration on this machine")),
        "{unwritten:?}"
    );
}

#[tokio::test]
async fn a_service_is_asked_on_the_port_it_speaks_its_contracts_on_and_not_where_it_listens() {
    let (stack, ctx, fake) = keyed(
        "contract-port",
        Some("the-key"),
        &[(ADAPTER, "127.0.0.1", 8081)],
    );
    let apart = crate::wiring::Filler {
        contract: Some(8081),
        ..filler(Some(&stack))
    };
    let asked = filling(&ctx, &apart).await;
    assert!(asked.is_ok(), "{:?}", asked.err());
    let mut placed = speaking(Some(8080));
    placed.contract = Some(8081);
    assert!(super::reached(&ctx, &stack, &placed).await.is_ok());
    assert!(fake.request().is_none(), "nothing was asked yet");
}

#[tokio::test]
async fn an_adapter_inside_the_guard_it_fronts_is_asked_where_that_guard_publishes_its_port() {
    const GUARD: &str = "tunnel";
    let (stack, _, _) = keyed("inside", Some("the-key"), &[]);
    let engine = Reporting::holding(&[ADAPTER, GUARD], Lifecycle::Running, Health::Healthy)
        .forwarding(&[(GUARD, "127.0.0.1", 18998, 8080)]);
    let fake = Fake::always(Answer::reply(
        200,
        r#"{"speaks":["network.egress-guard@1"],"upstream":"a tunnel","releases":[]}"#,
    ));
    let ctx = a_context()
        .engine(Arc::new(engine))
        .build()
        .with_http(fake.clone());

    let mut placed = speaking(Some(8080));
    placed.fronts = Some(GUARD.to_owned());
    let beside = super::reached(&ctx, &stack, &placed).await;
    assert!(
        beside
            .as_ref()
            .is_err_and(|why| why.contains(&format!("{ADAPTER} publishes no port"))),
        "an adapter fronting a guard it does not run inside is asked at its own port: {:?}",
        beside.err()
    );

    placed.fields.network = Some(lemonfiber_manifest::container::Network {
        fronted: true,
        ..lemonfiber_manifest::container::Network::default()
    });
    let inside = super::reached(&ctx, &stack, &placed).await;
    assert!(inside.is_ok(), "{:?}", inside.err());
    let fronted = crate::wiring::Filler {
        inside: Some(GUARD.to_owned()),
        ..filler(Some(&stack))
    };
    let about = match filling(&ctx, &fronted).await {
        Ok(adapter) => adapter.about().await.ok(),
        Err(why) => unreachable!("{why}"),
    };
    assert!(about.is_some());
    assert!(fake
        .request()
        .is_some_and(|request| request.url.starts_with("http://127.0.0.1:18998/")));
}

/// What only an update brings names the plugin to update, never the service of it that is asked.
#[tokio::test]
async fn a_service_that_is_behind_is_named_by_the_plugin_that_brought_it() {
    use crate::ports::service::{ActedOn, Declining as _, Failure};
    let (stack, ctx, _) = keyed("behind", Some("the-key"), &[(ADAPTER, "127.0.0.1", 8080)]);
    let filled = crate::wiring::Filler {
        contracts: vec!["invite.decline@1".to_owned()],
        ..filler(Some(&stack))
    };
    let adapter = match filling(&ctx, &filled).await {
        Ok(adapter) => lemonfiber_contract::capabilities::invite::decline::Adapter(adapter),
        Err(why) => unreachable!("{why}"),
    };
    let server = ActedOn {
        native: "native".to_owned(),
        address: "https://media:8920".to_owned(),
        locks: None,
    };

    let refused = adapter.hold("k", &[], Some(server)).await;

    assert!(
        matches!(
            &refused,
            Err(Failure::Unsupported { service, behind: Some(plugin), .. })
                if service == ADAPTER && plugin == "plex"
        ),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_service_is_asked_at_the_minors_its_manifest_declares() {
    use crate::ports::service::{ActedOn, Declining as _};
    let server = || {
        Some(ActedOn {
            native: "native".to_owned(),
            address: "https://media:8920".to_owned(),
            locks: None,
        })
    };
    for (spoken, sent) in [("invite.decline@1", false), ("invite.decline@1.1", true)] {
        let (stack, ctx, fake) = keyed("minors", Some("the-key"), &[(ADAPTER, "127.0.0.1", 8080)]);
        let mut placed = speaking(Some(8080));
        placed.speaks = vec![spoken.to_owned()];
        let filled = crate::wiring::Filler {
            contracts: vec![spoken.to_owned()],
            ..filler(Some(&stack))
        };
        for asked in [
            reached(&ctx, &stack, &placed).await,
            filling(&ctx, &filled).await,
        ] {
            let adapter = match asked {
                Ok(adapter) => lemonfiber_contract::capabilities::invite::decline::Adapter(adapter),
                Err(why) => unreachable!("{why}"),
            };
            let _ = adapter.hold("k", &[], server()).await;
            assert_eq!(fake.request().is_some(), sent, "{spoken}");
        }
    }
}

/// `ctx` with `password` kept in its secret store.
fn keeping(tag: &str, mut ctx: Ctx, password: &str) -> Ctx {
    let env = crate::test_support::env_without_password(tag);
    let kept = crate::settings::kept(
        &env.with_file_name(crate::config::paths::SECRETS),
        &[crate::settings::Keeping {
            name: "usenet-password",
            value: password,
            from: crate::settings::Source::Minted,
            at: 1,
        }],
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(()),
    );
    assert!(kept.is_ok());
    ctx.settings.env_file = Some(env.to_path_buf());
    crate::test_support::Holds::holding(ctx, env)
}

#[tokio::test]
async fn what_an_adapter_answers_repeats_no_value_the_store_holds_and_keeps_what_is_compared() {
    use lemonfiber_contract::capabilities::download::usenet::Adapter;
    use lemonfiber_ports::service::UsenetAccounts as _;

    let password = ["0f1e2d3c", "4b5a6978"].concat();
    let (stack, ctx, _) = keyed("words", Some("the-key"), &[(ADAPTER, "127.0.0.1", 8080)]);
    let answer = serde_json::json!([{
        "name": password,
        "enabled": true,
        "quota": null,
        "downloaded": 0,
        "daily": [],
        "expires_on": null,
        "standing": {
            "ready": 0,
            "configured": 8,
            "serving": false,
            "trouble": format!("482 AUTHINFO PASS {password} rejected"),
        },
    }]);
    let ctx = keeping("reaching-words", ctx, &password)
        .with_http(Fake::always(Answer::reply(200, answer.to_string())));
    let adapter = reached(&ctx, &stack, &speaking(Some(8080))).await;
    let accounts = match adapter {
        Ok(adapter) => Adapter(adapter).accounts().await.unwrap_or_default(),
        Err(why) => unreachable!("{why}"),
    };
    let account = accounts.first();
    assert_eq!(
        account.map(|one| one.name.as_str()),
        Some(password.as_str())
    );
    let standing = account.and_then(|one| one.standing.as_ref());
    assert_eq!(
        standing.and_then(|standing| standing.trouble.as_deref()),
        Some("482 AUTHINFO PASS <withheld> rejected")
    );
}

#[tokio::test]
async fn a_password_handed_over_is_not_repeated_by_what_is_asked_after_it_though_no_store_holds_it()
{
    use lemonfiber_contract::capabilities::download::usenet::Adapter;
    use lemonfiber_ports::service::{ProviderLogin, UsenetAccounts as _};

    let password = ["9c8b7a69", "58473625"].concat();
    let (stack, ctx, _) = keyed("handed", Some("the-key"), &[(ADAPTER, "127.0.0.1", 8080)]);
    let accounts = serde_json::json!([{
        "name": "news.example",
        "enabled": true,
        "quota": null,
        "downloaded": 0,
        "daily": [],
        "expires_on": null,
        "standing": {
            "ready": 0, "configured": 8, "serving": false,
            "trouble": format!("482 rejected {password}"),
        },
    }]);
    let ctx = ctx.with_http(Fake::by_path(vec![
        ("/set_provider", Answer::reply(200, "null")),
        ("/accounts", Answer::reply(200, accounts.to_string())),
    ]));
    let login = ProviderLogin {
        host: "news.example".to_owned(),
        port: 563,
        tls: true,
        username: "someone".to_owned(),
        password,
    };
    let mut trouble = Vec::new();
    for is_handed in [false, true] {
        let adapter = match reached(&ctx, &stack, &speaking(Some(8080))).await {
            Ok(adapter) => Adapter(adapter),
            Err(why) => unreachable!("{why}"),
        };
        if is_handed {
            assert!(adapter.set_provider(&login, 8).await.is_ok());
        }
        trouble.extend(adapter.accounts().await.unwrap_or_default());
    }
    let said: Vec<Option<String>> = trouble
        .into_iter()
        .map(|account| account.standing.and_then(|standing| standing.trouble))
        .collect();
    assert_eq!(
        said,
        [
            Some(format!("482 rejected {}", login.password)),
            Some("482 rejected <withheld>".to_owned()),
        ]
    );
}

#[tokio::test]
async fn a_later_run_that_tests_a_connection_hears_no_key_an_earlier_one_handed_on() {
    use lemonfiber_contract::capabilities::library::curate::Adapter;
    use lemonfiber_ports::service::Client as _;

    let key = ["1a2b3c4d", "5e6f7081"].concat();
    let (stack, ctx, _) = keyed("later", Some("the-key"), &[(ADAPTER, "127.0.0.1", 8080)]);
    let probed = serde_json::json!([{
        "id": "1",
        "reachable": false,
        "detail": format!("Unable to connect to http://sabnzbd:8080/api?mode=version&apikey={key}"),
    }]);
    let ctx = keeping("reaching-later", ctx, &key)
        .with_http(Fake::always(Answer::reply(200, probed.to_string())));
    let probes = match reached(&ctx, &stack, &speaking(Some(8080))).await {
        Ok(adapter) => Adapter(adapter).test_download_clients().await,
        Err(why) => unreachable!("{why}"),
    };
    assert_eq!(
        probes
            .ok()
            .and_then(|probes| probes.into_iter().next()?.detail),
        Some(
            "Unable to connect to http://sabnzbd:8080/api?mode=version&apikey=<withheld>"
                .to_owned()
        )
    );
}
