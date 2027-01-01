use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::providing::{Provided, held_at};

use super::{Asked, HOST, LEFT, LOGIN, PORT, provided, remember, seed_provider};
use crate::app::Ctx;
use crate::baseline::Baseline;
use crate::config::{Settings, store};
use crate::ports::service::{Failure, ProviderAt, ProviderLogin};
use crate::seed::State;
use crate::test_support::{a_context, env_without_password, held_secret, json, usenet};

/// The id the client is kept under.
const CLIENT: &str = "sabnzbd-adapter";

/// The provider's host the tests name.
const AT: &str = "news.provider.test";

/// The login the settings hold.
fn a_login() -> ProviderLogin {
    ProviderLogin {
        host: AT.to_owned(),
        port: 563,
        tls: true,
        username: "someone".to_owned(),
        password: "the-password".to_owned(),
    }
}

/// The same login at `host`.
fn at_host(host: &str) -> ProviderLogin {
    ProviderLogin {
        host: host.to_owned(),
        ..a_login()
    }
}

/// A context with a secret store of its own, beside an env file of the test `name`.
fn a_stack(name: &str) -> Ctx {
    let env = env_without_password(&format!("provider-{name}"));
    a_context()
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .holding(env)
        .build()
}

/// What setting `login` on `client` comes to, as [`CLIENT`], against `baseline`.
async fn handed(
    ctx: &Ctx,
    client: &Provided,
    login: &ProviderLogin,
    baseline: &mut Baseline,
) -> crate::seed::Wiring {
    let asked = Asked {
        id: CLIENT,
        name: "SABnzbd",
        login,
    };
    provided(
        ctx,
        client,
        &asked,
        "SABnzbd Usenet account".to_owned(),
        baseline,
    )
    .await
}

#[tokio::test]
async fn a_client_holding_no_account_at_the_host_is_handed_one_and_it_is_kept() {
    let ctx = a_stack("fresh");
    let client = Provided::default();
    let mut baseline = Baseline::new();

    let wiring = handed(&ctx, &client, &a_login(), &mut baseline).await;

    assert_eq!(wiring.state, State::Wired);
    assert_eq!(client.told(), vec![a_login()]);
    assert_eq!(baseline.expected(CLIENT, HOST), Some(AT));
    assert_eq!(baseline.expected(CLIENT, PORT), Some("563"));
    let kept = baseline.expected(CLIENT, LOGIN).unwrap_or_default();
    assert!(!kept.is_empty() && !kept.contains("the-password"), "{kept}");
}

#[tokio::test]
async fn an_added_account_opens_the_connections_the_setting_holds_and_a_held_one_keeps_its_own() {
    let ctx = a_stack("connections");
    let fresh = Provided::default();
    let _ = handed(&ctx, &fresh, &a_login(), &mut Baseline::new()).await;
    let settings = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::SETTINGS))
        .unwrap_or_default();
    let recorded = crate::settings::store::recorded(
        &settings,
        &[(crate::settings::own::USENET_CONNECTIONS.0, Some("20"))].into(),
    );
    let another = Provided::default();
    let _ = handed(&ctx, &another, &a_login(), &mut Baseline::new()).await;
    let held = Provided::with(vec![held_at(
        "the operator's",
        ProviderAt {
            port: 119,
            ..a_login().at()
        },
    )]);
    let _ = handed(&ctx, &held, &a_login(), &mut Baseline::new()).await;

    let opens = |client: &Provided| {
        client
            .holds()
            .first()
            .and_then(|account| account.standing.as_ref())
            .map(|standing| standing.configured)
    };
    assert!(recorded.is_ok());
    assert_eq!(opens(&fresh), Some(8));
    assert_eq!(opens(&another), Some(20));
    assert_eq!(opens(&held), None);
    assert_eq!(held.told(), vec![a_login()]);
}

#[tokio::test]
async fn a_client_still_holding_what_was_set_is_written_nothing() {
    let ctx = a_stack("held");
    let client = Provided::default();
    let mut baseline = Baseline::new();
    let _ = handed(&ctx, &client, &a_login(), &mut baseline).await;

    let again = handed(&ctx, &client, &a_login(), &mut baseline).await;

    assert_eq!(again.state, State::AlreadyWired);
    assert_eq!(client.told().len(), 1);
}

#[tokio::test]
async fn a_new_password_alone_is_set_again() {
    let ctx = a_stack("rotated");
    let client = Provided::default();
    let mut baseline = Baseline::new();
    let _ = handed(&ctx, &client, &a_login(), &mut baseline).await;
    let rotated = ProviderLogin {
        password: "a-new-one".to_owned(),
        ..a_login()
    };

    let again = handed(&ctx, &client, &rotated, &mut baseline).await;

    assert_eq!(again.state, State::Wired);
    assert_eq!(client.told().last(), Some(&rotated));
}

#[tokio::test]
async fn an_account_the_operator_changed_in_the_client_is_kept_as_drift() {
    let ctx = a_stack("drifted");
    let mut baseline = Baseline::new();
    remember(&ctx, &mut baseline, CLIENT, &a_login().at(), None);
    let theirs = ProviderAt {
        port: 119,
        ..a_login().at()
    };
    let client = Provided::with(vec![held_at("theirs", theirs)]);

    let wiring = handed(&ctx, &client, &a_login(), &mut baseline).await;

    assert_eq!(wiring.state, State::Drifted);
    assert!(client.told().is_empty());
}

#[tokio::test]
async fn an_account_set_up_by_hand_before_lemonfiber_is_taken_over_in_place() {
    let ctx = a_stack("adopted");
    let theirs = ProviderAt {
        port: 119,
        ..a_login().at()
    };
    let client = Provided::with(vec![held_at("theirs", theirs)]);

    let wiring = handed(&ctx, &client, &a_login(), &mut Baseline::new()).await;

    assert_eq!(wiring.state, State::Wired);
    let holds = client.holds();
    assert!(
        matches!(holds.as_slice(), [one] if one.name == "theirs"),
        "{holds:?}"
    );
}

#[tokio::test]
async fn a_rehearsal_says_where_it_would_set_the_account_and_never_as_whom() {
    let ctx = a_stack("rehearsed").rehearsing();
    let client = Provided::default();

    let wiring = handed(&ctx, &client, &a_login(), &mut Baseline::new()).await;

    assert!(client.told().is_empty());
    let State::WouldWire { yours, ours } = &wiring.state else {
        unreachable!("{:?}", wiring.state)
    };
    assert_eq!(yours, &None);
    assert_eq!(ours.as_deref(), Some("news.provider.test:563 over TLS"));
}

#[tokio::test]
async fn an_adapter_below_the_minor_is_skipped_with_a_warning_naming_the_update() {
    let ctx = a_stack("older");
    let client = Provided::default().failing(|| Failure::Unsupported {
        service: "sabnzbd-adapter".to_owned(),
        detail: "it speaks download.usenet@1.0".to_owned(),
        behind: None,
    });

    let wiring = handed(&ctx, &client, &a_login(), &mut Baseline::new()).await;

    assert!(
        matches!(&wiring.state, State::Skipped { reason } if reason.contains("update its plugin")),
        "{:?}",
        wiring.state
    );
    assert!(wiring.severity.is_warning());
}

#[tokio::test]
async fn a_client_that_does_not_answer_is_skipped_and_one_that_refuses_failed() {
    let ctx = a_stack("unreached");

    let silent = handed(
        &ctx,
        &Provided::default().unreadable(),
        &a_login(),
        &mut Baseline::new(),
    )
    .await;
    let refusing = handed(
        &ctx,
        &Provided::default().failing(|| Failure::Refused {
            service: "sabnzbd".to_owned(),
            detail: "the server list is locked".to_owned(),
        }),
        &a_login(),
        &mut Baseline::new(),
    )
    .await;
    let ignoring = handed(
        &ctx,
        &Provided::default().ignoring(),
        &a_login(),
        &mut Baseline::new(),
    )
    .await;

    assert!(
        matches!(silent.state, State::Skipped { .. }),
        "{:?}",
        silent.state
    );
    assert!(
        matches!(&refusing.state, State::Failed { detail } if detail.contains("locked")),
        "{:?}",
        refusing.state
    );
    assert!(
        matches!(&ignoring.state, State::Failed { detail } if detail.contains("no account")),
        "{:?}",
        ignoring.state
    );
}

#[tokio::test]
async fn an_account_left_at_a_host_no_longer_named_is_named_until_it_is_gone() {
    let ctx = a_stack("moved");
    let client = Provided::default();
    let mut baseline = Baseline::new();
    let _ = handed(&ctx, &client, &at_host("news.old.test"), &mut baseline).await;

    let moved = handed(&ctx, &client, &a_login(), &mut baseline).await;
    let still = handed(&ctx, &client, &a_login(), &mut baseline).await;

    assert_eq!(moved.state, State::Wired);
    assert!(moved.severity.is_warning());
    assert_eq!(still.state, State::AlreadyWired);
    assert!(still.severity.is_warning());
    assert_eq!(client.holds().len(), 2);
    assert_eq!(baseline.expected(CLIENT, LEFT), Some("news.old.test"));

    let gone = Provided::with(client.holds().into_iter().skip(1).collect());
    let after = handed(&ctx, &gone, &a_login(), &mut baseline).await;
    assert!(!after.severity.is_warning());
    assert_eq!(baseline.expected(CLIENT, LEFT), None);

    remember(&ctx, &mut baseline, CLIENT, &a_login().at(), None);
    baseline.record(CLIENT, LEFT, AT, ctx.stamp());
    let back = handed(&ctx, &gone, &a_login(), &mut baseline).await;
    assert!(!back.severity.is_warning());
    assert_eq!(baseline.expected(CLIENT, LEFT), None);
}

/// The shipped stack at `ctx`, its Usenet client moved into its plugin, trusting `trusted`
/// as first-party.
fn shipped(
    ctx: &Ctx,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> crate::wiring::Fillers {
    let project = crate::app::project::directory(ctx);
    crate::test_support::stack_fillers(
        lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK)
            .map(|manifest| manifest.services)
            .unwrap_or_default(),
        &usenet::moved().into_iter().collect::<Vec<_>>(),
        project.as_deref(),
        trusted,
    )
}

/// `ctx`'s settings holding [`a_login`], with Usenet on.
fn holding_the_login(ctx: &Ctx) {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    for (key, value) in [
        ("LEMONFIBER_USENET", "on"),
        ("USENET_HOST", AT),
        ("USENET_PORT", "563"),
        ("USENET_TLS", "on"),
        ("USENET_USER", "someone"),
    ] {
        assert!(store::set(&env, key, value).is_ok());
    }
    held_secret(&env, "USENET_PASS", "the-password");
}

#[tokio::test]
async fn no_login_sets_nothing_and_a_client_nothing_can_ask_is_skipped() {
    let ctx = a_stack("seeded");
    let fillers = shipped(&ctx, crate::plugin::first_party::EMBEDDED);
    assert!(
        seed_provider(&ctx, &fillers, &mut Baseline::new())
            .await
            .is_empty()
    );

    holding_the_login(&ctx);
    usenet::unkeyed(&ctx);

    let wirings = seed_provider(&ctx, &fillers, &mut Baseline::new()).await;

    assert!(
        matches!(wirings.as_slice(), [one] if matches!(&one.state, State::Skipped { reason } if reason.contains("cannot be asked"))),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn an_unapproved_third_party_usenet_client_is_not_granted_the_login_with_the_cure() {
    let ctx = a_stack("stranger");
    holding_the_login(&ctx);
    usenet::moved_in(&ctx);

    let wirings = seed_provider(&ctx, &shipped(&ctx, &[]), &mut Baseline::new()).await;

    assert!(
        matches!(wirings.first().map(|one| &one.state), Some(State::NotGranted { credential, cure })
            if credential == "USENET_PASS"
                && cure == "lemonfiber credentials grant sabnzbd USENET_PASS"),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_client_asked_over_its_contract_is_set_and_read_back_as_wired() {
    let accounts = vec![held_at(AT, a_login().at())];
    let http = Fake::by_path(vec![
        (usenet::operation("set_provider"), Answer::reply(204, "")),
        (
            usenet::operation("accounts"),
            Answer::reply(200, json(&accounts)),
        ),
    ]);
    let transport: Arc<Fake> = Arc::clone(&http);
    let mut ctx = a_stack("asked").with_http(transport);
    ctx.seams.engine = Arc::new(usenet::running());
    holding_the_login(&ctx);
    usenet::moved_in(&ctx);

    let wirings = seed_provider(
        &ctx,
        &shipped(&ctx, crate::plugin::first_party::EMBEDDED),
        &mut Baseline::new(),
    )
    .await;

    assert!(http.asked_for(usenet::operation("set_provider")));
    assert!(
        matches!(wirings.as_slice(), [one] if one.state == State::Wired),
        "{wirings:?}"
    );
}
