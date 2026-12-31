//! The request gate's routes: each upstream it answers for, and the key it holds there.

use super::*;
use crate::test_support::media;

/// The name the gate's media server key is filed under.
const APP: &str = crate::app_keys::GATE_APP;

/// A stack with the media server, the request service and TV, movie and music curators —
/// the music one files music the request service never asks for, so the gate has no route
/// to it — and, where `gating`, the request gate.
fn stack(gating: bool) -> Vec<lemonfiber_manifest::Service> {
    let mut services = vec![
        media_server_svc(),
        requests_svc(),
        curator("sonarr", 8989, "tv"),
        curator("radarr", 7878, "movies"),
        curator("lidarr", 8686, "music"),
    ];
    if gating {
        services.push(request_gate());
    }
    services
}

/// The parts every route here is reached through, moved into their plugins: the media
/// server and the request service.
fn moved_parts() -> Vec<crate::plugin::Installed> {
    media::moved()
        .into_iter()
        .chain(crate::test_support::requests::REQUESTS.installed())
        .collect()
}

/// `services` written at `project`, with [`moved_parts`] and each of its curators moved.
fn routed_at(
    services: Vec<lemonfiber_manifest::Service>,
    project: &std::path::Path,
) -> crate::wiring::Fillers {
    let installed: Vec<crate::plugin::Installed> = moved_parts()
        .into_iter()
        .chain(curators_moved(&services))
        .collect();
    guarded_beside(services, &installed, project)
}

/// The adapter in front of the curator `curator` moved into its plugin.
fn adapter_of(curator: &str) -> &'static str {
    crate::test_support::curators::ALL
        .iter()
        .find(|moved| moved.plugin == curator)
        .map_or("", |moved| moved.adapter)
}

/// Where the gate's key is written beside `curator`'s adapter, in the stack at `project`.
fn request_key_at(project: &std::path::Path, curator: &str) -> std::path::PathBuf {
    crate::plugin::key_file(project, adapter_of(curator))
        .with_file_name(lemonfiber_contract::adapter::REQUEST_KEY_FILE)
}

/// `key` written as the gate's key beside `curator`'s adapter, in the stack at `project`.
fn written_for(project: &std::path::Path, curator: &str, key: &str) {
    let at = request_key_at(project, curator);
    let _ = std::fs::create_dir_all(at.parent().unwrap_or(project));
    let _ = std::fs::write(at, format!("{key}\n"));
}

/// The gate's key written beside each of `curators`' adapters now, in the stack at
/// `project`.
fn keys_written(project: &std::path::Path, curators: &[&str]) -> Vec<(String, String)> {
    curators
        .iter()
        .map(|curator| {
            (
                (*curator).to_owned(),
                std::fs::read_to_string(request_key_at(project, curator))
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
            )
        })
        .collect()
}

/// The internal TLS port the media server declares.
const INTERNAL_TLS: u16 = 8920;

/// What the media server declares: a guard's terms, and its internal TLS port.
fn declared() -> crate::ports::service::Declared {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    declared.ports.internal_tls = Some(INTERNAL_TLS);
    declared
}

/// A media server filing `filed` under the gate's name and minting `minted`, taking a mint
/// where `mints` and a revocation where `revokes`.
fn serving(filed: &[&str], minted: &str, mints: bool, revokes: bool) -> Arc<Fake> {
    Fake::by_path(vec![
        (media::serve("declared"), media::answered(&declared())),
        (media::serve("filed_as"), media::answered(&filed)),
        (
            media::serve("mint"),
            if mints {
                media::answered(&minted)
            } else {
                media::refusing()
            },
        ),
        (
            media::serve("revoke"),
            if revokes {
                media::taken()
            } else {
                media::refusing()
            },
        ),
    ])
}

/// Whether `http` was asked to mint a key.
fn minted_on(http: &Fake) -> bool {
    http.asked_for(media::serve("mint"))
}

/// The majors of the API the moved media server answers in, which the gate forwards to.
fn moved_majors() -> Vec<u32> {
    crate::app::targets::MediaServer::of(&routed_at(stack(true), stack_root()))
        .and_then(|server| server.pairing)
        .map(|pairing| pairing.majors)
        .unwrap_or_default()
}

/// A stack directory beside a gate holding `held` as its media server key where it holds
/// one, lemonfiber holding the key it minted for each of `curators`, and a context asking
/// the media server moved into its plugin as its administrator where `administered`
/// says, answering over `http`.
fn gate_ctx(
    name: &str,
    administered: bool,
    curators: &[(&str, &str)],
    held: Option<&str>,
    http: Arc<Fake>,
) -> (Ctx, std::path::PathBuf, Arc<Gate>) {
    let gate = held.map_or_else(Gate::default, |held| {
        Gate::admitting(holding(curators, held))
    });
    gate_ctx_beside(name, administered, curators, gate, http)
}

/// The same, beside `gate`.
fn gate_ctx_beside(
    name: &str,
    administered: bool,
    curators: &[(&str, &str)],
    gate: Gate,
    http: Arc<Fake>,
) -> (Ctx, std::path::PathBuf, Arc<Gate>) {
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
            ..Settings::default()
        })
        .build()
        .with_http(http);
    for (curator, key) in curators {
        written_for(&at, curator, key);
    }
    let ctx = if administered {
        media::asking(ctx)
    } else {
        ctx
    };
    let gate = Arc::new(gate);
    (crate::test_support::gated(ctx, &at, &gate), at, gate)
}

/// The routes the gate should hold where lemonfiber minted each of `curators` its key and
/// `key` is its media server key, in the order the gate is handed them.
fn holding<C: AsRef<str>, K: AsRef<str>>(curators: &[(C, K)], key: &str) -> Vec<Gated> {
    let mut routes: Vec<Gated> = curators
        .iter()
        .map(|(curator, credential)| {
            let media_type = if curator.as_ref() == "sonarr" {
                "tv"
            } else {
                "movies"
            };
            Gated {
                target: Target::Curator {
                    media_type: media_type.to_owned(),
                },
                path: media_type.to_owned(),
                address: format!("http://{}:8080", adapter_of(curator.as_ref())),
                majors: Vec::new(),
                credential: credential.as_ref().to_owned(),
                tokens: Vec::new(),
            }
        })
        .collect();
    routes.push(Gated {
        target: Target::MediaServer { pins: Vec::new() },
        path: "jellyfin".to_owned(),
        address: media_server_svc_network_url(),
        majors: moved_majors(),
        credential: key.to_owned(),
        tokens: Vec::new(),
    });
    routes
}

/// [`holding`] without the media server's route: the curators' alone.
fn curators_holding<C: AsRef<str>, K: AsRef<str>>(curators: &[(C, K)]) -> Vec<Gated> {
    let mut routes = holding(curators, "");
    routes.retain(|route| matches!(route.target, Target::Curator { .. }));
    routes
}

/// Where the gate reaches the media server: at the id its plugin's server keeps on the
/// stack's network, on the port it listens on there.
fn media_server_svc_network_url() -> String {
    format!("https://jellyfin:{INTERNAL_TLS}")
}

/// The route `gate` admits under `path`, where it admits one.
fn route(gate: &Gate, path: &str) -> Option<Gated> {
    gate.routes().into_iter().find(|route| route.path == path)
}

/// The one wiring the step reports, and the keys it revoked.
async fn seeded(
    ctx: &Ctx,
    http: &Fake,
    gating: bool,
    project: &std::path::Path,
) -> (Option<State>, Vec<String>) {
    let fillers = routed_at(stack(gating), project);
    let server = crate::app::targets::MediaServer::of(&fillers);
    let wiring =
        super::super::gate::seed_gate_routes(ctx, &stack(gating), &fillers, server.as_ref()).await;
    (
        wiring.into_iter().next().map(|one| one.state),
        revoked(http),
    )
}

/// Every key revoked over `http`.
fn revoked(http: &Fake) -> Vec<String> {
    http.requests()
        .into_iter()
        .filter(|asked| asked.url.ends_with(media::serve("revoke")))
        .filter_map(|asked| serde_json::from_str::<serde_json::Value>(asked.body.as_deref()?).ok())
        .filter_map(|asked| asked.get("key")?.as_str().map(str::to_owned))
        .collect()
}

/// Both curators, with the gate's key written beside each one's adapter.
const CURATORS: &[(&str, &str)] = &[("sonarr", "sonarrs"), ("radarr", "radarrs")];

/// The movie curator alone.
const MOVIES_ONLY: &[(&str, &str)] = &[("radarr", "radarrs")];

/// Both curators, by name.
const BOTH: [&str; 2] = ["sonarr", "radarr"];

/// A stack whose gate holds nothing has a key minted for it, and is handed a route for
/// each curator, named for the media it files and reaching its adapter under a key minted
/// for the gate there in place of whatever the adapter held, and one for the media server,
/// with the new key.
#[tokio::test]
async fn the_routes_are_written_with_a_key_of_the_gates_own() {
    let http = serving(&[], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx("gate-routes-minted", true, CURATORS, None, http.clone());

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    let keys = keys_written(&at, &BOTH);
    assert_eq!(state, Some(State::Wired));
    assert_eq!(gate.routes(), holding(&keys, "fresh"));
    for ((_, key), (_, before)) in keys.iter().zip(CURATORS) {
        assert!(!key.is_empty() && key != before, "{key}");
    }
    // The gate forwards to the majors of the API the plugin's server answers in, and to
    // nothing else.
    assert!(!moved_majors().is_empty());
    assert_eq!(
        route(&gate, "jellyfin").map(|one| one.majors),
        Some(moved_majors())
    );
    assert!(revoked.is_empty(), "{revoked:?}");
    assert!(http
        .requests()
        .iter()
        .any(|asked| asked.url.ends_with(media::serve("filed_as"))
            && asked.body.as_deref() == Some(format!(r#"{{"app":"{APP}"}}"#).as_str())));
}

/// A key minted for the gate that the stream guard cannot be told of is revoked again, and
/// the gate is handed no route.
#[tokio::test]
async fn a_key_the_stream_guard_cannot_be_told_of_is_revoked_and_handed_to_nobody() {
    let http = serving(&[], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx("gate-key-untold", true, CURATORS, None, http.clone());
    let installed: Vec<_> = moved_parts()
        .into_iter()
        .chain([crate::test_support::a_stream_guard(1)])
        .collect();
    let fillers = super::guarded_beside(stack(true), &installed, &at);
    let server = crate::app::targets::MediaServer::of(&fillers);

    let wirings =
        super::super::gate::seed_gate_routes(&ctx, &stack(true), &fillers, server.as_ref()).await;

    assert!(
        wirings.iter().any(|one| matches!(
            &one.state,
            State::Failed { detail } if detail.contains("could not be told")
        )),
        "{wirings:?}"
    );
    assert_eq!(revoked(&http), vec!["fresh".to_owned()]);
    assert!(gate.routes().is_empty());
}

/// Routes that already say what they should, under a key the media server lists, are left
/// alone.
#[tokio::test]
async fn routes_that_hold_are_left_alone() {
    let http = serving(&["kept"], "fresh", true, true);
    let (ctx, at, _) = gate_ctx(
        "gate-routes-kept",
        true,
        CURATORS,
        Some("kept"),
        http.clone(),
    );

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(state, Some(State::AlreadyWired));
    assert!(revoked.is_empty(), "{revoked:?}");
}

/// A curator's adapter holding no key the gate presents is given one written in place of
/// what it held, which reaches the gate under the same media server key, and a key filed
/// under the gate's name that the routes do not hold is revoked.
#[tokio::test]
async fn a_moved_curator_key_is_written_and_strays_revoked() {
    let http = serving(&["stray", "kept"], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx(
        "gate-routes-moved",
        true,
        CURATORS,
        Some("kept"),
        http.clone(),
    );
    written_for(&at, "sonarr", "regenerated");

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    let keys = keys_written(&at, &BOTH);
    assert_eq!(state, Some(State::Wired));
    assert_eq!(gate.routes(), holding(&keys, "kept"));
    let of = |curator: &str| {
        keys.iter()
            .find(|(named, _)| named == curator)
            .map(|(_, key)| key.as_str())
    };
    assert!(
        of("sonarr").is_some_and(|key| !["regenerated", "sonarrs"].contains(&key)),
        "{keys:?}"
    );
    assert_eq!(of("radarr"), Some("radarrs"));
    assert_eq!(revoked, vec!["stray".to_owned()]);
}

/// Every line the gate's pass reports beside its own, by connection and state.
#[cfg(unix)]
async fn unrouted(ctx: &Ctx, project: &std::path::Path) -> Vec<(String, State)> {
    let fillers = routed_at(stack(true), project);
    let server = crate::app::targets::MediaServer::of(&fillers);
    super::super::gate::seed_gate_routes(ctx, &stack(true), &fillers, server.as_ref())
        .await
        .into_iter()
        .skip(1)
        .map(|one| (one.connection, one.state))
        .collect()
}

/// A curator whose adapter keeps something other than a plain file of its own where the
/// gate's key is written has no route, and the pass says why; the other is routed.
#[cfg(unix)]
#[tokio::test]
async fn a_curator_whose_adapter_cannot_hold_the_gates_key_has_no_route() {
    let http = serving(&[], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx("gate-routes-keyless", true, MOVIES_ONLY, None, http.clone());
    let elsewhere = at.join("elsewhere");
    let _ = std::fs::write(&elsewhere, "not-the-gates\n");
    let linked = request_key_at(&at, "sonarr");
    let _ = std::fs::create_dir_all(linked.parent().unwrap_or(&at));
    let _ = std::os::unix::fs::symlink(&elsewhere, &linked);

    let said = unrouted(&ctx, &at).await;

    assert_eq!(
        gate.routes(),
        holding(&keys_written(&at, &["radarr"]), "fresh")
    );
    assert_eq!(
        said,
        vec![(
            "Sonarr routed through the request gate".to_owned(),
            State::Failed {
                detail: "the request gate's key on Sonarr adapter is not a plain file of its \
                         own, so it was left as it is"
                    .to_owned()
            }
        )]
    );
    assert_eq!(
        std::fs::read_to_string(&elsewhere).ok().as_deref(),
        Some("not-the-gates\n")
    );
}

/// A key the routes hold that the media server no longer lists is replaced, and what was
/// filed before the replacement is revoked once the routes are written.
#[tokio::test]
async fn a_key_the_media_server_dropped_is_replaced() {
    let http = serving(&["stray"], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx(
        "gate-routes-dropped",
        true,
        CURATORS,
        Some("gone"),
        http.clone(),
    );

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(gate.routes(), holding(CURATORS, "fresh"));
    assert_eq!(revoked, vec!["stray".to_owned()]);
}

/// A stack that no longer runs the gate has every key filed under its name revoked; one
/// that never ran it, with nothing filed, says nothing.
#[tokio::test]
async fn removing_the_gate_revokes_its_key() {
    let http = serving(&["kept"], "fresh", true, true);
    let (ctx, at, _) = gate_ctx(
        "gate-routes-retired",
        true,
        CURATORS,
        Some("kept"),
        http.clone(),
    );
    let (state, revoked) = seeded(&ctx, &http, false, &at).await;
    assert_eq!(state, Some(State::Wired));
    assert_eq!(revoked, vec!["kept".to_owned()]);

    let http = serving(&[], "fresh", true, true);
    let (ctx, at, _) = gate_ctx("gate-routes-none", true, CURATORS, None, http.clone());
    assert_eq!(seeded(&ctx, &http, false, &at).await.0, None);
}

/// A rehearsal mints, writes and revokes nothing, and says what would change: the routes
/// by their names, never their credentials, or the keys where only they would.
#[tokio::test]
async fn a_rehearsal_mints_writes_and_revokes_nothing() {
    let routed = "routes to tv, movies, jellyfin".to_owned();
    for (name, keys, held_now, moved, expected) in [
        (
            "gate-routes-would-mint",
            &[][..],
            None,
            false,
            State::WouldWire {
                yours: Some("no routes".to_owned()),
                ours: Some(routed.clone()),
            },
        ),
        (
            "gate-routes-would-move",
            &["kept"][..],
            Some("kept"),
            true,
            State::WouldWire {
                yours: Some("routes to movies, jellyfin".to_owned()),
                ours: Some(routed.clone()),
            },
        ),
        (
            "gate-routes-would-revoke",
            &["stray", "kept"][..],
            Some("kept"),
            false,
            State::WouldWire {
                yours: Some(format!("2 keys filed as {APP}")),
                ours: Some(format!("one key filed as {APP}")),
            },
        ),
    ] {
        let http = serving(keys, "fresh", true, true);
        let written = if moved { MOVIES_ONLY } else { CURATORS };
        let (mut ctx, at, gate) = gate_ctx(name, true, written, held_now, http.clone());
        if moved {
            written_for(&at, "sonarr", "sonarrs");
        }
        ctx.dry_run = true;
        let before = gate.routes();
        let keys = keys_written(&at, &BOTH);

        let (state, revoked) = seeded(&ctx, &http, true, &at).await;

        assert_eq!(state, Some(expected), "{name}");
        assert!(revoked.is_empty(), "{name}: {revoked:?}");
        assert!(!minted_on(&http), "{name}");
        assert_eq!(gate.routes(), before, "{name}");
        assert_eq!(keys_written(&at, &BOTH), keys, "{name}");
    }
}

/// A rehearsal before the first run says it would mint the key; a server lemonfiber does
/// not administer is left alone, and so is a stack without the gate.
#[tokio::test]
async fn without_an_administrator_only_a_rehearsal_says_anything() {
    let http = serving(&[], "fresh", true, true);
    let (mut ctx, at, _) = gate_ctx(
        "gate-routes-unadministered",
        false,
        CURATORS,
        None,
        http.clone(),
    );

    assert_eq!(seeded(&ctx, &http, true, &at).await.0, None);
    ctx.dry_run = true;
    assert_eq!(seeded(&ctx, &http, false, &at).await.0, None);
    assert_eq!(
        seeded(&ctx, &http, true, &at).await.0,
        Some(State::WouldWire {
            yours: None,
            ours: None,
        })
    );
    assert!(http.requests().is_empty());
}

/// A stack with no media server the gate answers for still has a route to each curator
/// the request service fulfils through, and nothing is asked of any server.
#[tokio::test]
async fn without_a_media_server_the_curators_are_still_routed() {
    let http = serving(&[], "fresh", true, true);
    let curators = [("sonarr", "sonarr-key")];
    let (ctx, project, gate) = gate_ctx(
        "gate-routes-no-media-server",
        true,
        &curators,
        None,
        http.clone(),
    );
    let services = vec![
        requests_svc(),
        curator("sonarr", 8989, "tv"),
        request_gate(),
    ];

    let wiring = super::super::gate::seed_gate_routes(
        &ctx,
        &services,
        &routed_at(services.clone(), &project),
        served(&services).as_ref(),
    )
    .await;

    assert_eq!(
        wiring.into_iter().next().map(|one| one.state),
        Some(State::Wired)
    );
    assert_eq!(
        gate.routes(),
        curators_holding(&keys_written(&project, &["sonarr"]))
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// What the gate's routes come to where only `services` stand.
async fn curators_seeded(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &crate::wiring::Fillers,
) -> Option<State> {
    super::super::gate::seed_gate_routes(ctx, services, fillers, served(services).as_ref())
        .await
        .into_iter()
        .next()
        .map(|one| one.state)
}

/// Without a media server the gate answers for, a rehearsal says what it would hand over
/// and hands nothing, a run hands the curators' routes over and the next leaves them alone,
/// and routes the gate will not take are reported.
#[tokio::test]
async fn the_curators_routes_alone_are_rehearsed_held_and_reported() {
    let http = serving(&[], "fresh", true, true);
    let curators = [("sonarr", "sonarr-key")];
    let (mut ctx, project, gate) = gate_ctx(
        "gate-routes-curators-alone",
        true,
        &curators,
        None,
        http.clone(),
    );
    let services = vec![
        requests_svc(),
        curator("sonarr", 8989, "tv"),
        request_gate(),
    ];
    let fillers = routed_at(services.clone(), &project);

    ctx.dry_run = true;
    let rehearsed = curators_seeded(&ctx, &services, &fillers).await;
    ctx.dry_run = false;
    assert!(
        matches!(
            rehearsed,
            Some(State::WouldWire {
                yours: Some(_),
                ours: Some(_)
            })
        ),
        "{rehearsed:?}"
    );
    assert!(gate.routes().is_empty());

    assert_eq!(
        curators_seeded(&ctx, &services, &fillers).await,
        Some(State::Wired)
    );
    assert_eq!(
        curators_seeded(&ctx, &services, &fillers).await,
        Some(State::AlreadyWired)
    );
    assert_eq!(
        gate.routes(),
        curators_holding(&keys_written(&project, &["sonarr"]))
    );

    let (refusing, project, _) = gate_ctx_beside(
        "gate-routes-curators-refused",
        true,
        &curators,
        Gate::default().refusing(&["admit"]),
        http.clone(),
    );
    let fillers = routed_at(services.clone(), &project);
    let failed = curators_seeded(&refusing, &services, &fillers).await;
    assert!(
        matches!(&failed, Some(State::Failed { detail })
            if detail.starts_with("the routes could not be handed to the request gate: ")),
        "{failed:?}"
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// The key the gate holds is told by its SHA-256, so a second key filed under its name
/// that shares its short fingerprint is not taken for it.
#[test]
fn the_key_the_gate_holds_is_told_from_one_sharing_its_short_fingerprint() {
    const HELD: &str = "000000000000031d";
    const TWIN: &str = "00000000000008d8";
    assert_eq!(
        crate::ports::fingerprint(HELD),
        crate::ports::fingerprint(TWIN)
    );
    let admitted = [crate::ports::service::Admitted::of(
        &crate::ports::service::Gated {
            target: crate::ports::service::Target::MediaServer { pins: Vec::new() },
            path: "jellyfin".to_owned(),
            address: "http://jellyfin:8096".to_owned(),
            majors: Vec::new(),
            credential: HELD.to_owned(),
            tokens: Vec::new(),
        },
    )];

    assert_eq!(
        super::super::gate::held(&admitted, &[TWIN.to_owned(), HELD.to_owned()]),
        Some(HELD.to_owned())
    );
    assert_eq!(
        super::super::gate::held(&admitted, &[TWIN.to_owned()]),
        None
    );
}

/// A gate the media server's key may not be handed to is given no route to the server,
/// and every key filed under its name there is revoked, since nothing holds it.
#[tokio::test]
async fn a_gate_the_media_servers_key_may_not_reach_holds_none() {
    let http = serving(&["stale"], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx("gate-withheld", true, CURATORS, None, http.clone());
    let mut services = stack(false);
    services.retain(|service| service.id != crate::app::gating::SERVICE);
    let installed: Vec<_> = moved_parts()
        .into_iter()
        .chain([crate::test_support::asking_the_server_as_the_gate(
            crate::test_support::contracted(
                "stranger",
                crate::app::gating::SERVICE,
                lemonfiber_contract::capabilities::request::gate::CAPABILITY,
            ),
        )])
        .collect();
    let fillers = fillers_trusting(
        services,
        &installed,
        &at,
        crate::plugin::first_party::EMBEDDED,
    );
    let server = crate::app::targets::MediaServer::of(&fillers);

    let wirings =
        super::super::gate::seed_gate_routes(&ctx, &stack(true), &fillers, server.as_ref()).await;

    assert_eq!(revoked(&http), vec!["stale".to_owned()], "{wirings:?}");
    assert!(gate.routes().is_empty());

    let unlisted = vec![(media::serve("filed_as"), media::unavailable())];
    let unread = super::super::gate::seed_gate_routes(
        &ctx.with_http(Fake::by_path(unlisted)),
        &stack(true),
        &fillers,
        server.as_ref(),
    )
    .await;
    let said = format!("{unread:?}");
    assert!(said.contains("until lemonfiber seed revokes it"), "{said}");
}

/// A stack that names no gate of its own asked for no route to the media server, even
/// beside a plugin's gate that may hold its key: every key filed under the gate's name is
/// revoked, and a key list the server will not give is left for a later run.
#[tokio::test]
async fn a_stack_naming_no_gate_revokes_its_key_beside_a_plugins() {
    let http = serving(&["stale"], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx("gate-unnamed", true, CURATORS, None, http.clone());
    let installed: Vec<_> = moved_parts()
        .into_iter()
        .chain([crate::test_support::a_contracted_gate()])
        .collect();
    let trusted: Vec<_> = crate::test_support::GATE_TRUSTED
        .into_iter()
        .chain(crate::plugin::first_party::EMBEDDED.iter().copied())
        .collect();
    let fillers = fillers_trusting(stack(false), &installed, &at, &trusted);
    let server = crate::app::targets::MediaServer::of(&fillers);

    let wirings =
        super::super::gate::seed_gate_routes(&ctx, &stack(false), &fillers, server.as_ref()).await;

    let unlisted = Fake::by_path(vec![(media::serve("filed_as"), media::refusing())]);
    let unread = super::super::gate::seed_gate_routes(
        &ctx.with_http(unlisted.clone()),
        &stack(false),
        &fillers,
        server.as_ref(),
    )
    .await;

    assert_eq!(
        wirings.into_iter().map(|one| one.state).collect::<Vec<_>>(),
        vec![State::Wired]
    );
    assert_eq!(revoked(&http), vec!["stale".to_owned()]);
    assert!(gate.routes().is_empty());
    assert!(unread.is_empty(), "{unread:?}");
    assert!(unlisted.asked_for(media::serve("filed_as")));
}

mod following;

mod refusing;

mod running;

mod pinning;

mod rotating;

mod former;
