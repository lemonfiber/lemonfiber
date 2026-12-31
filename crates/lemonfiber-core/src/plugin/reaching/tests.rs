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
        operated: None,
        own: None,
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

/// The record of a connection in the place of `service`.
fn connected_to(service: &str) -> String {
    format!(
        r#"{{"service":"{service}","mark":"a1b2c3","server":{{"id":"4815162342","name":"Living room","version":"12.4"}},"address":"http://192.168.1.20:8096","line":{{"address":"http://host.docker.internal:8096","port":8096,"tls_port":8920}}}}"#
    )
}

/// A media server's adapter reached on a machine whose record of the connection holds
/// `written`, and its transport, which answers every call with nothing.
async fn answering_for_a_media_server(
    tag: &str,
    written: &str,
) -> (Scratch, Arc<Fake>, lemonfiber_contract::Contracted) {
    let (stack, mut ctx, _) = keyed(tag, Some("the-key"), &[(ADAPTER, "127.0.0.1", 8080)]);
    let fake = Fake::always(Answer::reply(200, "null"));
    ctx = ctx.with_http(fake.clone());
    ctx.settings.env_file = Some(stack.join(".env"));
    let _ = std::fs::write(stack.join(crate::config::paths::CONNECTED), written);
    let placed = crate::plugin::Placed {
        fronts: Some("the-server".to_owned()),
        ..speaking(Some(8080))
    };
    match reached(&ctx, &stack, &placed).await {
        Ok(adapter) => (stack, fake, adapter),
        Err(why) => unreachable!("{why}"),
    }
}

#[tokio::test]
async fn an_act_on_a_server_lemonfiber_does_not_run_never_leaves() {
    use crate::ports::service::{Failure, Fronted, Furnishing, Library, Screening};
    use lemonfiber_contract::capabilities::media::serve;

    for (tag, written) in [
        ("connected", connected_to("the-server")),
        ("unread", "not a record".to_owned()),
    ] {
        let (_stack, fake, adapter) = answering_for_a_media_server(tag, &written).await;
        let server = serve::Adapter(adapter);

        for (act, answer) in [
            ("restart", server.restart().await),
            ("rescan", server.rescan().await),
            ("furnish", server.furnish(&[]).await.map(|_| ())),
        ] {
            assert!(
                matches!(answer, Err(Failure::LeftToOperator { .. })),
                "{tag}: {act}: {answer:?}"
            );
        }
        assert!(fake.requests().is_empty(), "{tag}: nothing is sent");

        let known = tag == "connected";
        assert_eq!(server.sign_out("a-phone").await.is_ok(), known, "{tag}");
        assert_eq!(fake.asked_for("/media.serve/v1/sign_out"), known, "{tag}");
    }
}

#[tokio::test]
async fn a_server_lemonfiber_runs_is_asked_everything() {
    use crate::ports::service::Fronted;
    use lemonfiber_contract::capabilities::media::serve;

    let (_stack, fake, adapter) =
        answering_for_a_media_server("own", &connected_to("another-server")).await;

    assert!(serve::Adapter(adapter).restart().await.is_ok());
    assert!(fake.asked_for("/media.serve/v1/restart"));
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
