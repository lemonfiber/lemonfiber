use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::passwords::{a_password, another_password};
use lemonfiber_fixtures::providing::{Provided, held_at};

use super::{Reached, Set, clients, described, login, propagated, same, set, tag, unset};
use crate::app::{Ctx, Setting};
use crate::config::{PROVIDER_PASS_KEY, Settings, env::EnvFile, provider_login_from_env, store};
use crate::credential::Reach;
use crate::ports::service::{Failure, ProviderAt, ProviderLogin};
use crate::stack::Source;
use crate::test_support::{a_context, env_without_password, held_secret, json, usenet};
use crate::validate::{Credential, Validation, Validator};

/// The provider's host the tests name.
const HOST: &str = "news.provider.test";

/// The connections the tests have an account a client adds open.
const ADDED: u32 = 12;

/// The login the tests hand a client.
fn a_login() -> ProviderLogin {
    ProviderLogin {
        host: HOST.to_owned(),
        port: 563,
        tls: true,
        username: "someone".to_owned(),
        password: "the-password".to_owned(),
    }
}

/// Where and as whom `login` reaches its provider.
fn at(login: &ProviderLogin) -> ProviderAt {
    login.at()
}

/// An environment file holding `lines`.
fn file(lines: &[(&str, &str)]) -> EnvFile {
    let mut file = EnvFile::default();
    for (key, value) in lines {
        file.set(key, value);
    }
    file
}

/// Every half of a login, with Usenet on.
const WHOLE: [(&str, &str); 6] = [
    ("LEMONFIBER_USENET", "on"),
    ("USENET_HOST", HOST),
    ("USENET_PORT", "563"),
    ("USENET_TLS", "on"),
    ("USENET_USER", "someone"),
    ("USENET_PASS", "the-password"),
];

#[test]
fn a_whole_login_is_read_with_usenet_on() {
    assert_eq!(provider_login_from_env(&file(&WHOLE)), Some(a_login()));
}

#[test]
fn no_login_is_read_with_usenet_off_a_half_blank_or_a_port_that_is_none() {
    let off = [("LEMONFIBER_USENET", "off")];
    let blank = [("USENET_USER", " ")];
    let port = [("USENET_PORT", "nntps")];
    for changed in [&off[..], &blank[..], &port[..]] {
        let mut lines: Vec<(&str, &str)> = WHOLE
            .iter()
            .filter(|(key, _)| changed.iter().all(|(other, _)| other != key))
            .copied()
            .collect();
        lines.extend_from_slice(changed);
        assert_eq!(provider_login_from_env(&file(&lines)), None, "{changed:?}");
    }
    let without_password: Vec<(&str, &str)> = WHOLE
        .iter()
        .filter(|(key, _)| *key != "USENET_PASS")
        .copied()
        .collect();
    assert_eq!(provider_login_from_env(&file(&without_password)), None);
}

#[test]
fn neither_half_of_a_login_that_identifies_the_account_is_debug_printed() {
    let printed = format!("{:?} {:?}", a_login(), at(&a_login()));

    assert!(!printed.contains("the-password"), "{printed}");
    assert!(!printed.contains("someone"), "{printed}");
    assert!(printed.contains(HOST), "{printed}");
}

#[tokio::test]
async fn a_client_handed_the_login_holds_it_as_it_reads_back() {
    let client = Provided::default();

    let outcome = set(&client, &a_login(), ADDED).await;

    assert!(
        matches!(&outcome, Set::Held(held) if same(held, &a_login())),
        "{outcome:?}"
    );
    assert_eq!(client.told(), vec![a_login()]);
    assert_eq!(
        client
            .holds()
            .first()
            .and_then(|account| account.standing.as_ref())
            .map(|standing| standing.configured),
        Some(u64::from(ADDED))
    );
}

#[tokio::test]
async fn an_account_held_at_the_host_is_taken_over_and_one_elsewhere_left_alone() {
    let elsewhere = ProviderAt {
        host: "news.other.test".to_owned(),
        ..at(&a_login())
    };
    let before = ProviderAt {
        host: "NEWS.provider.test".to_owned(),
        port: 119,
        ..at(&a_login())
    };
    let client = Provided::with(vec![
        held_at("the operator's", before),
        held_at("a block", elsewhere.clone()),
    ]);

    let outcome = set(&client, &a_login(), ADDED).await;

    assert!(matches!(outcome, Set::Held(_)), "{outcome:?}");
    let holds = client.holds();
    assert!(
        matches!(holds.as_slice(), [taken, left] if taken.standing.is_none()
            && left.at.as_ref() == Some(&elsewhere)),
        "{holds:?}"
    );
}

#[tokio::test]
async fn each_way_a_client_is_not_handed_the_login_is_told_apart() {
    let unsupported = set(
        &Provided::default().failing(|| Failure::Unsupported {
            service: "sabnzbd-adapter".to_owned(),
            detail: "an older adapter".to_owned(),
            behind: None,
        }),
        &a_login(),
        ADDED,
    )
    .await;
    let refused = set(
        &Provided::default().failing(|| Failure::Refused {
            service: "sabnzbd".to_owned(),
            detail: "no".to_owned(),
        }),
        &a_login(),
        ADDED,
    )
    .await;
    let unread = set(&Provided::default().unreadable(), &a_login(), ADDED).await;
    let ignored = set(&Provided::default().ignoring(), &a_login(), ADDED).await;
    let other = ProviderAt {
        port: 119,
        ..at(&a_login())
    };
    let elsewhere = set(
        &Provided::with(vec![held_at("old", other)]).ignoring(),
        &a_login(),
        ADDED,
    )
    .await;

    assert!(matches!(&unsupported, Set::Unsupported(detail) if detail == "an older adapter"));
    assert!(matches!(refused, Set::Failed(Failure::Refused { .. })));
    assert!(matches!(unread, Set::Failed(Failure::Unavailable { .. })));
    assert!(matches!(ignored, Set::Unheld(None)));
    assert!(matches!(&elsewhere, Set::Unheld(Some(held)) if held.port == 119));
    let said: Vec<String> = [&unsupported, &refused, &unread, &ignored, &elsewhere]
        .into_iter()
        .filter_map(|outcome| unset("SABnzbd", outcome))
        .collect();
    assert!(
        matches!(said.as_slice(), [older, refusing, _, empty, other]
            if older.contains("update its plugin")
                && refusing.contains("could not be handed")
                && empty.contains("no account at its host")
                && other.contains(":119 over TLS")),
        "{said:?}"
    );
    assert!(said.iter().all(|one| !one.contains("someone")), "{said:?}");
    assert_eq!(unset("SABnzbd", &Set::Held(at(&a_login()))), None);
}

#[test]
fn an_account_is_described_by_where_it_is_and_never_as_whom() {
    let plain = ProviderAt {
        tls: false,
        port: 119,
        ..at(&a_login())
    };

    assert_eq!(
        described(&at(&a_login())),
        "news.provider.test:563 over TLS"
    );
    assert_eq!(described(&plain), "news.provider.test:119 without TLS");
}

/// A context over an env file of its own holding a whole login, the password in the secret
/// store, its Usenet client moved into its plugin and keyed where `keyed`, over `http`.
fn a_stack(scratch: &str, http: Arc<Fake>, keyed: bool) -> Ctx {
    let env = env_without_password(&format!("providing-{scratch}"));
    for (key, value) in WHOLE.iter().filter(|(key, _)| *key != "USENET_PASS") {
        assert!(store::set(&env, key, value).is_ok());
    }
    held_secret(&env, "USENET_PASS", "the-password");
    let mut ctx = a_context()
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .holding(env)
        .build()
        .with_http(http);
    ctx.seams.engine = Arc::new(usenet::running());
    if keyed {
        usenet::moved_in(&ctx);
    } else {
        usenet::unkeyed(&ctx);
    }
    ctx
}

/// The shipped stack, its Usenet client moved into its plugin.
fn fillers(ctx: &Ctx) -> crate::wiring::Fillers {
    trusting(ctx, crate::plugin::first_party::EMBEDDED)
}

/// The shipped stack, its Usenet client moved into its plugin, trusting `trusted` as
/// first-party.
fn trusting(
    ctx: &Ctx,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> crate::wiring::Fillers {
    let Ok(manifest) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        unreachable!("the shipped stack reads")
    };
    let installed: Vec<_> = usenet::moved().into_iter().collect();
    let project = crate::app::project::directory(ctx);
    crate::test_support::stack_fillers(manifest.services, &installed, project.as_deref(), trusted)
}

/// A Usenet client taking the login and reading back `holds`.
fn answering(holds: &[ProviderAt]) -> Arc<Fake> {
    let accounts: Vec<_> = holds
        .iter()
        .map(|one| held_at(&one.host, one.clone()))
        .collect();
    Fake::by_path(vec![
        (usenet::operation("set_provider"), Answer::reply(204, "")),
        (
            usenet::operation("accounts"),
            Answer::reply(200, json(&accounts)),
        ),
    ])
}

#[tokio::test]
async fn the_login_the_settings_hold_reaches_the_client_and_is_reported_updated() {
    let http = answering(&[at(&a_login())]);
    let ctx = a_stack("handed", Arc::clone(&http), true);

    assert_eq!(login(&ctx), Some(a_login()));
    let reached = propagated(&ctx, &fillers(&ctx)).await;

    assert!(http.asked_for(usenet::operation("set_provider")));
    assert!(
        matches!(reached.as_slice(), [one] if one.reach == Reach::Updated
            && one.consumer.contains("the Usenet client")),
        "{reached:?}"
    );
    let kept = crate::seed::run::load_baseline(&ctx).starting().0;
    assert_eq!(kept.expected(usenet::ADAPTER, "provider:host"), Some(HOST));
}

#[tokio::test]
async fn a_client_reading_back_another_account_is_reported_not_updated() {
    let other = ProviderAt {
        port: 119,
        ..at(&a_login())
    };
    let ctx = a_stack("unheld", answering(&[other]), true);

    let reached = propagated(&ctx, &fillers(&ctx)).await;

    assert!(
        matches!(reached.first().map(|one| &one.reach), Some(Reach::Failed { detail }) if detail.why().contains(":119")),
        "{reached:?}"
    );
}

#[tokio::test]
async fn a_client_nothing_here_can_ask_is_reported_not_updated() {
    let ctx = a_stack("unkeyed", answering(&[]), false);

    let found = clients(&ctx, &fillers(&ctx)).await;
    let reached = propagated(&ctx, &fillers(&ctx)).await;

    assert!(matches!(found.as_slice(), [one] if matches!(one.reached, Reached::Unanswered)));
    assert!(
        matches!(reached.first().map(|one| &one.reach), Some(Reach::Failed { detail }) if detail.why().contains("could not be asked")),
        "{reached:?}"
    );
}

#[tokio::test]
async fn no_login_reaches_no_client() {
    let ctx = a_context().build();

    assert_eq!(login(&ctx), None);
    assert!(propagated(&ctx, &fillers(&ctx)).await.is_empty());
}

#[tokio::test]
async fn a_login_is_tagged_under_the_store_s_own_key_and_never_by_its_value() {
    let ctx = a_stack("tagged", answering(&[]), true);

    let minted = tag(&ctx, &a_login(), true);
    let again = tag(&ctx, &a_login(), false);
    let changed = tag(
        &ctx,
        &ProviderLogin {
            password: "another".to_owned(),
            ..a_login()
        },
        false,
    );

    assert!(minted.is_some());
    assert_eq!(again, minted);
    assert_ne!(changed, minted);
    assert!(minted.is_some_and(|tag| !tag.contains("the-password")));
}

#[tokio::test]
async fn words_a_client_answers_with_never_carry_the_login() {
    let refused: fn() -> Failure = || Failure::Refused {
        service: "sabnzbd".to_owned(),
        detail: "someone could not log in with the-password".to_owned(),
    };
    let disallowed: fn() -> Failure = || Failure::Disallowed {
        service: "sabnzbd".to_owned(),
        detail: "someone could not log in with the-password".to_owned(),
    };

    for failing in [refused, disallowed] {
        let outcome = set(&Provided::default().failing(failing), &a_login(), ADDED).await;

        let said = unset("SABnzbd", &outcome).unwrap_or_default();
        assert!(!said.contains("the-password"), "{said}");
        assert!(!said.contains("someone"), "{said}");
        assert!(said.contains("could not log in"), "{said}");
    }
}

#[tokio::test]
async fn an_unapproved_third_party_usenet_client_is_never_handed_the_login_and_is_named_with_the_cure()
 {
    let http = answering(&[at(&a_login())]);
    let ctx = a_stack("stranger", Arc::clone(&http), true);

    let found = clients(&ctx, &trusting(&ctx, &[])).await;
    let reached = propagated(&ctx, &trusting(&ctx, &[])).await;

    assert!(
        matches!(found.first().map(|one| &one.reached), Some(Reached::Withheld(withheld)) if withheld.plugin == usenet::PLUGIN),
        "{}",
        found.len()
    );
    assert!(!http.asked_for(usenet::operation("set_provider")));
    assert!(
        matches!(reached.first().map(|one| &one.reach), Some(Reach::Failed { detail })
            if detail.why().contains("third-party plugin")
                && detail.why().contains("lemonfiber credentials grant sabnzbd USENET_PASS")
                && !detail.why().contains("the-password")),
        "{reached:?}"
    );
}

/// A validator proving every credential it is handed.
struct Proving;

#[async_trait::async_trait]
impl Validator for Proving {
    async fn validate(&self, _credential: &Credential) -> Validation {
        Validation::Valid {
            observed: "answered".to_owned(),
        }
    }
}

/// What `config set` of `USENET_PASS` to `password` at `ctx` reports reaching.
async fn set_through_config(ctx: Ctx, password: &str) -> Vec<crate::credential::Propagation> {
    crate::app::configuring::set(
        &ctx.with_validator(Arc::new(Proving)),
        Setting::to(PROVIDER_PASS_KEY, password).agreed(true),
    )
    .await
    .map(|report| report.consumers)
    .unwrap_or_default()
}

#[tokio::test]
async fn a_password_set_through_config_reaches_the_client_beside_lemonfiber_s_own_check() {
    let http = answering(&[at(&a_login())]);
    let ctx = a_stack("config-set", Arc::clone(&http), true);

    let consumers = set_through_config(ctx, &a_password()).await;

    assert!(http.asked_for(usenet::operation("set_provider")));
    assert!(
        matches!(consumers.as_slice(), [client, own]
            if client.consumer.contains("the Usenet client")
                && client.reach == Reach::Updated
                && own.reach == Reach::Updated),
        "{consumers:?}"
    );
}

#[tokio::test]
async fn a_password_set_where_the_stack_cannot_be_read_reaches_no_client() {
    let http = answering(&[at(&a_login())]);
    let mut ctx = a_stack("config-unread", Arc::clone(&http), true);
    ctx.stack = Source::External(std::path::Path::new("/lemonfiber/no/such/stack"));

    let consumers = set_through_config(ctx, &a_password()).await;

    assert!(!http.asked_for(usenet::operation("set_provider")));
    assert!(consumers.is_empty(), "{consumers:?}");
}

#[tokio::test]
async fn a_usenet_client_waiting_for_its_setup_is_handed_no_login_until_it_is_given_it() {
    let http = answering(&[at(&a_login())]);
    let ctx = a_stack("config-waiting", Arc::clone(&http), true);
    usenet::waiting(&ctx);

    let consumers = set_through_config(ctx.clone(), &a_password()).await;

    assert!(!http.asked_for(usenet::operation("set_provider")));
    assert!(consumers.is_empty(), "{consumers:?}");

    crate::test_support::given_secret(&ctx, usenet::PLUGIN, usenet::HELD_BY_THE_OPERATOR);

    let consumers = set_through_config(ctx, &another_password()).await;

    assert!(http.asked_for(usenet::operation("set_provider")));
    assert!(
        matches!(consumers.first(), Some(client) if client.consumer.contains("the Usenet client")),
        "{consumers:?}"
    );
}

/// The shipped stack, its Usenet client moved into a third-party plugin holding `granted`.
fn granted(ctx: &Ctx, granted: &[crate::plugin::Grant]) -> crate::wiring::Fillers {
    let Ok(manifest) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        unreachable!("the shipped stack reads")
    };
    let installed: Vec<_> = usenet::moved()
        .into_iter()
        .map(|mut one| {
            granted.clone_into(&mut one.granted);
            one
        })
        .collect();
    let project = crate::app::project::directory(ctx);
    crate::test_support::stack_fillers(manifest.services, &installed, project.as_deref(), &[])
}

#[tokio::test]
async fn a_third_party_usenet_client_the_operator_approved_is_handed_the_login() {
    let http = answering(&[at(&a_login())]);
    let ctx = a_stack("approved", Arc::clone(&http), true);
    let fillers = granted(
        &ctx,
        &[crate::plugin::Grant {
            credential: crate::config::PROVIDER_PASS_KEY.to_owned(),
            owner: crate::plugin::Owner::Operator,
            serves: crate::wiring::USENET_LOGIN.capability.to_owned(),
            asks: Some(usenet::PLUGIN.to_owned()),
            at: None,
        }],
    );

    let reached = propagated(&ctx, &fillers).await;

    assert!(http.asked_for(usenet::operation("set_provider")));
    assert_eq!(
        reached.first().map(|one| &one.reach),
        Some(&Reach::Updated),
        "{reached:?}"
    );
}

#[tokio::test]
async fn a_grant_of_another_services_credential_hands_a_third_party_client_no_login() {
    let http = answering(&[at(&a_login())]);
    let ctx = a_stack("misgranted", Arc::clone(&http), true);
    let fillers = granted(
        &ctx,
        &[crate::plugin::Grant {
            credential: crate::config::PROVIDER_PASS_KEY.to_owned(),
            owner: crate::plugin::Owner::Service("sabnzbd".to_owned()),
            serves: crate::wiring::USENET_LOGIN.capability.to_owned(),
            asks: None,
            at: None,
        }],
    );

    let reached = propagated(&ctx, &fillers).await;

    assert!(!http.asked_for(usenet::operation("set_provider")));
    assert!(
        matches!(
            reached.first().map(|one| &one.reach),
            Some(Reach::Failed { .. })
        ),
        "{reached:?}"
    );
}

#[tokio::test]
async fn the_doctor_reads_the_login_a_third_party_client_waits_for_until_it_is_granted() {
    use crate::doctor::withheld::Grants;
    let ctx = a_stack("waits", answering(&[]), false);
    let (Ok(stack), Some(mut client)) = (
        lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK),
        usenet::moved(),
    ) else {
        unreachable!("the shipped stack and the Usenet client's plugin read")
    };
    "built-elsewhere".clone_into(&mut client.tree);
    let mut register = crate::plugin::Register::default();
    assert!(register.record(client).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let waiting = crate::app::plugins::granting::OperatorsWaiting::of(&ctx, &stack);

    let withheld = waiting.withheld().await;
    assert!(
        matches!(withheld.as_deref(), Ok([one])
            if one.credential == "USENET_PASS" && one.plugin == usenet::PLUGIN && one.of.is_none()),
        "{withheld:?}"
    );

    assert!(register.regrant(
        usenet::PLUGIN,
        &crate::plugin::Grant {
            credential: crate::config::PROVIDER_PASS_KEY.to_owned(),
            owner: crate::plugin::Owner::Operator,
            serves: crate::wiring::USENET_LOGIN.capability.to_owned(),
            asks: Some(usenet::PLUGIN.to_owned()),
            at: None,
        },
        true
    ));
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    assert_eq!(waiting.withheld().await, Ok(Vec::new()));
}

#[tokio::test]
async fn an_unmanaged_client_is_handed_no_login_and_reported_not_updated() {
    let http = answering(&[at(&a_login())]);
    let ctx = a_stack("unmanaged", Arc::clone(&http), true);
    let unmanaged = [usenet::PLUGIN, usenet::ADAPTER].map(str::to_owned).into();

    let reached = propagated(&ctx, &fillers(&ctx).leaving(unmanaged)).await;

    assert!(
        matches!(reached.as_slice(), [one] if one.consumer == "SABnzbd, the Usenet client"
            && matches!(&one.reach, Reach::Failed { detail }
                if detail.why() == crate::unmanaged::UNWRITTEN)),
        "{reached:?}"
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}
