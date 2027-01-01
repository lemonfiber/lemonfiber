//! The media server's cross-origin allow-list, held to the household front door's origin.

use super::*;
use crate::test_support::media;

/// The domain the stack's proxy publishes the household's names under.
const DOMAIN: &str = "home.lemonfiber.app";

/// The origin the front door below is reached at: the request service, which the household
/// reaches through the stack's proxy alone, at its label under [`DOMAIN`].
const DOOR: &str = "https://requests.home.lemonfiber.app";

/// A service published to the household.
fn published(mut service: lemonfiber_manifest::Service) -> lemonfiber_manifest::Service {
    service.bind = Some(lemonfiber_manifest::Bind::Lan);
    service
}

/// A stack with the media server and the request service, both on the household tier.
fn stack() -> Vec<lemonfiber_manifest::Service> {
    vec![published(media_server_svc()), published(requests_svc())]
}

/// A context whose household is reached at a recorded address and the stack's proxy at
/// [`DOMAIN`], with every part the bundle installs recorded, asking the media server moved
/// into its plugin as its administrator where `administered` says, answering over `http`.
fn cors_ctx(name: &str, administered: bool, http: Arc<Fake>) -> Ctx {
    let mut ctx = unmoved_ctx(name, administered, http);
    crate::test_support::adapted::parts_recorded(&ctx);
    ctx.settings.household_domain = Some(DOMAIN.to_owned());
    ctx
}

/// As [`cors_ctx`], with no part recorded.
fn unmoved_ctx(name: &str, administered: bool, http: Arc<Fake>) -> Ctx {
    // Kept rather than scoped to this helper, because the context reads the file long
    // after the helper returns and a scratch directory goes when its handle does.
    let at_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let at = at_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::create_dir_all(&at);
    let env = at.join(".env");
    let _ = std::fs::write(&env, "DATA_ROOT=/srv/media\n");
    let ctx = a_context()
        .holding(at_scratch)
        .environment(crate::platform::Environment::LinuxNative)
        .settings(Settings {
            env_file: Some(env),
            household_host: Some("192.168.1.20".to_owned()),
            ..Settings::default()
        })
        .build()
        .with_http(http);
    if administered {
        media::asking(ctx)
    } else {
        ctx
    }
}

/// A media server whose allow-list reads as `held`, taking no list and one origin where
/// `takes`.
fn serving(held: &[&str], takes: bool) -> Arc<Fake> {
    Fake::by_path(vec![
        (media::serve("allowed_origins"), media::answered(&held)),
        (
            media::serve("allow_origins"),
            media::refused(lemonfiber_contract::wire::Kind::Unsupported),
        ),
        (
            media::serve("allow_only"),
            if takes {
                media::taken()
            } else {
                media::refusing()
            },
        ),
    ])
}

/// The allow-list at the media server's default, and once it names the front door alone.
const OPEN: &[&str] = &["*"];
const CLOSED: &[&str] = &[DOOR];

/// The origins each write to the allow-list over `http` named, in order.
fn written(http: &Fake) -> Vec<String> {
    http.requests()
        .into_iter()
        .filter(|asked| asked.url.ends_with(media::serve("allow_only")))
        .filter_map(|asked| serde_json::from_str::<serde_json::Value>(asked.body.as_deref()?).ok())
        .filter_map(|asked| asked.get("origin")?.as_str().map(str::to_owned))
        .collect()
}

/// The one wiring this pass reports over `services`, holding the media server the shipped
/// stack's identity ask settles on among them.
async fn seeded(ctx: &Ctx, services: &[lemonfiber_manifest::Service]) -> Option<Wiring> {
    super::super::cors::seed_cors(
        ctx,
        services,
        &crate::wiring::Fillers::default(),
        served(services).as_ref(),
    )
    .await
}

/// The one wiring this pass reports over [`stack`], and the configurations it wrote.
async fn seeded_cors(ctx: &Ctx, http: &Fake) -> (Option<State>, Vec<String>) {
    let wiring = seeded(ctx, &stack()).await;
    (wiring.map(|one| one.state), written(http))
}

/// An open list is closed to the front door's origin, and the pass says it wired it.
#[tokio::test]
async fn an_open_list_is_closed_to_the_front_door() {
    let http = serving(OPEN, true);
    let ctx = cors_ctx("cors-open", true, http.clone());

    let (state, written) = seeded_cors(&ctx, &http).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(written, vec![DOOR.to_owned()]);
}

/// A list already naming the front door alone is left as it is.
#[tokio::test]
async fn a_list_naming_the_door_alone_is_left_alone() {
    let http = serving(CLOSED, true);
    let ctx = cors_ctx("cors-closed", true, http.clone());

    let (state, written) = seeded_cors(&ctx, &http).await;

    assert_eq!(state, Some(State::AlreadyWired));
    assert!(written.is_empty(), "{written:?}");
}

/// A list naming an address the front door has moved from follows it.
#[tokio::test]
async fn a_list_follows_the_front_door_when_it_moves() {
    let http = serving(&["http://192.168.1.9:5055"], true);
    let ctx = cors_ctx("cors-moved", true, http.clone());

    let (state, written) = seeded_cors(&ctx, &http).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(written.len(), 1, "{written:?}");
}

/// A rehearsal says what it would write over what is there, and writes nothing.
#[tokio::test]
async fn a_rehearsal_says_what_it_would_write_and_writes_nothing() {
    let http = serving(&[], true);
    let mut ctx = cors_ctx("cors-rehearsed", true, http.clone());
    ctx.dry_run = true;

    let (state, written) = seeded_cors(&ctx, &http).await;

    assert_eq!(
        state,
        Some(State::WouldWire {
            yours: Some("every origin".to_owned()),
            ours: Some(DOOR.to_owned()),
        })
    );
    assert!(written.is_empty(), "{written:?}");
}

/// With no front door address the list is left as it stands and the pass warns, naming
/// the domain the proxy publishes the request service under as the fix, because the empty
/// list is the one that opens it.
#[tokio::test]
async fn with_no_front_door_address_nothing_is_written_and_the_pass_warns() {
    let http = serving(OPEN, true);
    let mut ctx = cors_ctx("cors-nowhere", true, http.clone());
    ctx.settings.household_host = None;
    ctx.settings.household_domain = None;

    let wiring = seeded(&ctx, &stack()).await;

    assert!(
        wiring.as_ref().is_some_and(|one| is_skipped(one)
            && fixed_by(one, "domain=")
            && fixed_by(one, "up proxy")
            && broken_by(one, "from any origin")),
        "{wiring:?}"
    );
    assert!(written(&http).is_empty(), "{:?}", http.requests());
}

/// With no front door address, what is said of the list is what was read of it: the origins
/// it names, and nothing of them where it could not be read or there is nobody to ask it as.
#[tokio::test]
async fn with_no_front_door_address_only_what_was_read_of_the_list_is_said() {
    for (name, administered, http, said) in [
        (
            "cors-nowhere-named",
            true,
            serving(&["http://192.168.1.9:5055"], true),
            "from http://192.168.1.9:5055,",
        ),
        (
            "cors-nowhere-silent",
            true,
            Fake::silent(),
            "could not be read",
        ),
        (
            "cors-nowhere-rehearsed",
            false,
            serving(OPEN, true),
            "could not be read",
        ),
    ] {
        let mut ctx = cors_ctx(name, administered, http.clone());
        ctx.settings.household_host = None;
        ctx.settings.household_domain = None;
        ctx.dry_run = !administered;

        let wiring = seeded(&ctx, &stack()).await;

        assert!(
            wiring.as_ref().is_some_and(|one| is_skipped(one)
                && broken_by(one, said)
                && !broken_by(one, "any origin")),
            "{name}: {wiring:?}"
        );
        assert!(written(&http).is_empty(), "{name}");
    }
}

/// Where two proxies front the household and nobody has chosen, the list is neither read nor
/// written, and the pass names both and the command that chooses each.
#[tokio::test]
async fn two_proxies_nobody_chose_between_are_both_named_and_no_origin_is_claimed() {
    let http = serving(CLOSED, true);
    let ctx = unmoved_ctx("cors-two-proxies", true, http.clone());
    crate::test_support::adapted::parts_recorded(&ctx);
    let mut adapter = crate::test_support::a_placed("other-adapter", &["proxy.front"], Some(8080));
    adapter.fronts = Some("other".to_owned());
    let rival = crate::test_support::an_installed(
        "other",
        vec![crate::test_support::a_placed("other", &[], None), adapter],
    );
    let mut installed = crate::test_support::adapted::installed_parts();
    installed.push(rival);
    let fillers = fillers_beside(stack(), &installed, stack_root());

    let wiring =
        super::super::cors::seed_cors(&ctx, &stack(), &fillers, served(&stack()).as_ref()).await;

    assert!(
        wiring.as_ref().is_some_and(|one| is_skipped(one)
            && broken_by(one, "Caddy")
            && broken_by(one, "other the stand-in")
            && broken_by(one, "neither read nor changed")
            && !broken_by(one, "any origin")
            && fixed_by(one, "lemonfiber wiring fill proxy.front caddy-adapter")
            && fixed_by(one, "lemonfiber wiring fill proxy.front other-adapter")),
        "{wiring:?}"
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// Whether `wiring` warns, saying `what` of what is wrong.
fn broken_by(wiring: &Wiring, what: &str) -> bool {
    matches!(&wiring.severity,
        crate::seed::Severity::Warning { breakage, .. } if breakage.contains(what))
}

/// Whether `wiring` warns, naming `fix` in what it says to do.
fn fixed_by(wiring: &Wiring, fix: &str) -> bool {
    matches!(&wiring.severity,
        crate::seed::Severity::Warning { remediation, .. } if remediation.contains(fix))
}

/// A media server lemonfiber holds no account on is not configured; a rehearsal before
/// the identity step has minted one says what the run would write, whether or not a
/// request service asks for the server; and a stack with no media server has nothing to
/// hold.
#[tokio::test]
async fn without_a_credential_or_a_media_server_nothing_is_asked() {
    let http = serving(OPEN, true);
    let ctx = cors_ctx("cors-uncredentialled", false, http.clone());
    assert!(seeded(&ctx, &stack()).await.is_none());

    let mut rehearsing = cors_ctx("cors-uncredentialled-rehearsed", false, http.clone());
    rehearsing.dry_run = true;
    let wiring = seeded(&rehearsing, &stack()).await;
    assert_eq!(
        wiring.map(|one| one.state),
        Some(State::WouldWire {
            yours: None,
            ours: Some(DOOR.to_owned()),
        })
    );

    assert!(
        seeded(&rehearsing, &[published(media_server_svc())])
            .await
            .is_some()
    );
    assert!(seeded(&ctx, &[published(requests_svc())]).await.is_none());
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A media server that cannot be read is reported rather than written over.
#[tokio::test]
async fn a_media_server_that_cannot_be_read_is_reported() {
    let http = Fake::silent();
    let ctx = cors_ctx("cors-silent", true, http.clone());

    let (state, written) = seeded_cors(&ctx, &http).await;

    assert!(
        matches!(state, Some(State::Skipped { .. } | State::Failed { .. })),
        "{state:?}"
    );
    assert!(written.is_empty(), "{written:?}");
}

/// A rehearsal over a list that names origins says which it would replace.
#[tokio::test]
async fn a_rehearsal_names_the_origins_it_would_replace() {
    let http = serving(&["*", "http://elsewhere:80"], true);
    let mut ctx = cors_ctx("cors-rehearsed-named", true, http.clone());
    ctx.dry_run = true;

    let (state, _) = seeded_cors(&ctx, &http).await;

    assert_eq!(
        state,
        Some(State::WouldWire {
            yours: Some("*, http://elsewhere:80".to_owned()),
            ours: Some(DOOR.to_owned()),
        })
    );
}

/// A write the media server refuses is reported rather than called done.
#[tokio::test]
async fn a_write_the_media_server_refuses_is_reported() {
    let http = serving(OPEN, false);
    let ctx = cors_ctx("cors-refused", true, http.clone());

    let (state, written) = seeded_cors(&ctx, &http).await;

    assert!(
        matches!(state, Some(State::Failed { .. } | State::Skipped { .. })),
        "{state:?}"
    );
    assert_eq!(written.len(), 1, "{written:?}");
}

/// A stack that publishes nothing to the household, and a door that publishes no port,
/// leave no origin to name, so nothing is written and the pass warns.
#[tokio::test]
async fn a_stack_with_no_door_or_a_door_with_no_port_names_no_origin() {
    let mut portless = crate::door::fixtures::watching();
    portless.port = None;
    for (name, services) in [
        ("cors-no-door", vec![media_server_svc(), requests_svc()]),
        ("cors-no-port", vec![media_server_svc(), portless]),
    ] {
        let http = serving(OPEN, true);
        let ctx = unmoved_ctx(name, true, http.clone());

        let wiring = seeded(&ctx, &services).await;

        assert!(
            wiring
                .as_ref()
                .is_some_and(|one| is_skipped(one) && fixed_by(one, "lan-host=")),
            "{name}: {wiring:?}"
        );
        assert!(written(&http).is_empty(), "{name}: {:?}", http.requests());
    }
}

/// **A stranger's origin is never allowed to read the media server.** Another plugin's
/// request service, published through the proxy at the configured domain and named as the
/// front door, does not put its origin on the media server's allow-list: the list stays
/// on the door the stack and its first-party parts make.
#[tokio::test]
async fn a_strangers_door_never_puts_its_origin_on_the_allow_list() {
    let http = serving(OPEN, true);
    let base = cors_ctx("cors-plugin-door", true, http.clone());
    let ctx = Ctx {
        settings: Settings {
            front_door: Some("requests".to_owned()),
            ..base.settings.clone()
        },
        ..base
    };
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    let mut register =
        crate::app::plugins::read(&ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    assert!(
        register
            .record(crate::door::fixtures::fronted(
                "requests",
                Some("request.intake@1"),
                Some("ask"),
            ))
            .is_ok()
    );
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());

    let wiring = seeded(&ctx, &stack()).await;
    let written = written(&http);

    assert!(
        wiring.is_some_and(|wiring| !matches!(&wiring.state,
            State::WouldWire { ours: Some(origin), .. } if origin.contains("://ask."))),
        "a stranger's origin was offered for the allow-list"
    );
    assert_eq!(written, vec![DOOR.to_owned()]);
}

/// A media server taking a list is handed every origin the household reaches it from, and
/// is asked for no single origin.
#[tokio::test]
async fn a_server_taking_a_list_is_handed_the_list() {
    let http = Fake::by_path(vec![
        (
            media::serve("allowed_origins"),
            media::answered(&["http://192.168.1.9:5055"]),
        ),
        (media::serve("allow_origins"), media::taken()),
    ]);
    let ctx = cors_ctx("cors-listed", true, http.clone());

    let (state, written) = seeded_cors(&ctx, &http).await;
    let listed: Vec<serde_json::Value> = media::served(&http.requests(), "allow_origins");

    assert_eq!(state, Some(State::Wired));
    assert!(written.is_empty(), "{written:?}");
    assert!(
        listed.iter().any(|asked| asked.to_string().contains(DOOR)),
        "{listed:?}"
    );
}

/// The web surface's own origin joins the front door's on the list: its household
/// address where it was offered to the network, this machine's loopback address where it
/// was not, each encrypted where it presented a certificate.
#[tokio::test]
async fn the_web_surface_is_listed_where_the_last_run_served_it() {
    for (served, origin) in [
        (
            crate::companion::served::Served {
                port: 8443,
                encrypted: true,
                network: true,
            },
            "https://192.168.1.20:8443",
        ),
        (
            crate::companion::served::Served {
                port: 8080,
                encrypted: false,
                network: false,
            },
            "http://127.0.0.1:8080",
        ),
    ] {
        let http = Fake::by_path(vec![
            (
                media::serve("allowed_origins"),
                media::answered(&["http://192.168.1.9:5055"]),
            ),
            (media::serve("allow_origins"), media::taken()),
        ]);
        let mut ctx = cors_ctx(&format!("cors-console-{}", served.port), true, http.clone());
        let companion = lemonfiber_fixtures::scratch::Scratch::named(&format!(
            "cors-console-companion-{}",
            served.port
        ));
        let _ = std::fs::create_dir_all(&companion);
        assert!(crate::companion::served::record(&companion, served).is_ok());
        ctx.settings.companion = Some(companion.to_path_buf());

        let (state, _) = seeded_cors(&ctx, &http).await;
        let listed = media::served(&http.requests(), "allow_origins");

        assert_eq!(state, Some(State::Wired), "{origin}");
        assert!(
            listed
                .iter()
                .any(|asked| asked.to_string().contains(origin)),
            "{origin}: {listed:?}"
        );
    }
}

/// A list the media server refuses for any reason but taking none is reported, and no
/// single origin is asked for in its place.
#[tokio::test]
async fn a_list_the_media_server_refuses_is_reported_and_no_single_origin_asked_for() {
    let http = Fake::by_path(vec![
        (media::serve("allowed_origins"), media::answered(&OPEN)),
        (media::serve("allow_origins"), media::refusing()),
        (media::serve("allow_only"), media::taken()),
    ]);
    let ctx = cors_ctx("cors-list-refused", true, http.clone());

    let (state, _) = seeded_cors(&ctx, &http).await;

    assert!(
        matches!(state, Some(State::Failed { .. } | State::Skipped { .. })),
        "{state:?}"
    );
    assert!(media::served(&http.requests(), "allow_only").is_empty());
}

/// Where no domain is recorded, the request service the stack's proxy alone publishes is
/// the front door at this machine on the port the proxy publishes for it, and that is the
/// origin the list names.
#[tokio::test]
async fn a_door_only_the_proxy_publishes_is_named_at_the_proxy_port_with_no_domain() {
    let http = serving(OPEN, true);
    let ctx = unmoved_ctx("cors-proxy-port", true, http.clone());
    crate::test_support::adapted::parts_recorded(&ctx);
    let fillers = fillers_beside(
        stack(),
        &crate::test_support::adapted::installed_parts(),
        stack_root(),
    );

    let wiring =
        super::super::cors::seed_cors(&ctx, &stack(), &fillers, served(&stack()).as_ref()).await;

    assert_eq!(wiring.map(|one| one.state), Some(State::Wired));
    assert_eq!(written(&http), vec!["http://192.168.1.20:5055".to_owned()]);
}
