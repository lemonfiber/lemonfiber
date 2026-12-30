//! A request service speaking `request.intake`: set up, told and read over the contract.

use super::*;
use crate::instant::Instant;
use crate::test_support::{CONTRACTED_REQUESTS, CONTRACTED_REQUESTS_AT};

/// The stack's manifest beside a plugin `intake` whose service, under
/// [`CONTRACTED_REQUESTS`], fills `request.intake` over the contract and is what asks for
/// the identity source, holding `granted`, with the stack's media server moved into its
/// plugin: what every test here stands on.
fn contracted_requests_stack(
    granted: &[crate::plugin::Grant],
) -> Option<(lemonfiber_manifest::Manifest, Vec<crate::plugin::Installed>)> {
    let mut intake = contracted("intake", CONTRACTED_REQUESTS, "request.intake");
    intake.granted = granted.to_vec();
    for placed in &mut intake.services {
        placed.asks = vec![crate::plugin::Asking {
            native: None,
            capability: crate::app::targets::IDENTITY.to_owned(),
            each: false,
            files: None,
            media_types: Vec::new(),
        }];
    }
    let mut manifest = crate::test_support::stack().manifest().ok()?;
    manifest.services = vec![media_server_svc()];
    manifest
        .wirings
        .retain(|wiring| wiring.asks.as_deref() != Some(crate::app::targets::IDENTITY));
    let installed = crate::test_support::media::moved()
        .into_iter()
        .chain([intake])
        .collect();
    Some((manifest, installed))
}

/// The wiring of [`contracted_requests_stack`] holding `granted`, with `trusted` and every
/// plugin this build embeds as the first-party plugins.
fn beside_contracted_requests(
    project: &std::path::Path,
    trusted: &[crate::plugin::first_party::FirstParty],
    granted: &[crate::plugin::Grant],
) -> crate::wiring::Fillers {
    contracted_requests_stack(granted)
        .map(|(manifest, installed)| {
            let trusted: Vec<_> = trusted
                .iter()
                .copied()
                .chain(crate::plugin::first_party::EMBEDDED.iter().copied())
                .collect();
            crate::wiring::Fillers::trusting(
                &manifest,
                &installed,
                &crate::wiring::Chosen::default(),
                Some(project),
                &trusted,
            )
        })
        .unwrap_or_default()
}

/// A grant to `intake` of the media server's administrator's username and password, as
/// the server whose id is `of`'s, approved: the setting it is kept under read off the
/// stack where `intake` is a stranger.
fn the_administrator_granted(project: &std::path::Path, of: Option<&str>) -> crate::plugin::Grant {
    let server =
        crate::app::targets::MediaServer::of(&beside_contracted_requests(project, &[], &[]));
    crate::plugin::Grant {
        credential: server
            .as_ref()
            .map(|one| one.setting.clone())
            .unwrap_or_default(),
        owner: crate::plugin::Owner::Service(
            of.map(str::to_owned)
                .or_else(|| server.as_ref().map(|one| one.served.id.clone()))
                .unwrap_or_default(),
        ),
        serves: crate::app::targets::IDENTITY.to_owned(),
        asks: Some(CONTRACTED_REQUESTS.to_owned()),
        at: Some(Instant::from_seconds(1)),
    }
}

/// A context over `project` reaching the contracted request service where `keyed`, with
/// the media server's administrator's password recorded in `env` and every call answered
/// by `http`.
fn contracted_identity_ctx(
    project: &std::path::Path,
    env: &std::path::Path,
    keyed: bool,
    http: Arc<Fake>,
) -> Ctx {
    if let Some(parent) = env.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    crate::test_support::recorded_as(
        env,
        crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
        ADMINISTRATOR,
    );
    let mut ctx = contracted_ctx(project, CONTRACTED_REQUESTS, keyed, http)
        .with_random(Arc::new(FixedRandom(Some(vec![0x11; 24]))));
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.seams.confined = crate::test_support::media::holding_keys(
        Arc::clone(&ctx.seams.confined),
        &[crate::test_support::media::ADAPTER],
    );
    ctx
}

/// The media server's administrator's password a contracted test records.
const ADMINISTRATOR: &str = "the-stacks-administrator";

/// Both halves of the identity step over `fillers`, on a stack without the gate.
async fn identity_over(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
) -> (Vec<Wiring>, crate::baseline::Baseline) {
    let server = crate::app::targets::MediaServer::of(fillers);
    let admin = super::super::identity::seed_media_server_admin(ctx, server.as_ref()).await;
    super::super::seed_request_identity(
        ctx,
        &[media_server_svc()],
        fillers,
        &mut crate::baseline::Baseline::new(),
        server.as_ref(),
        admin,
    )
    .await
}

/// **A first-party request service speaking `request.intake`, or a third-party one
/// granted the media server's administrator, is set up and told over it.** It is signed in
/// through the media server over the contract, what the household is told is written over
/// the contract and recorded under its own id, and the bundled request service's API is
/// never asked.
#[tokio::test]
async fn a_first_party_or_granted_request_service_is_set_up_and_told_over_the_contract() {
    for (tag, trusted, granted) in [
        ("first-party", &first_party("intake")[..], false),
        ("granted", &[][..], true),
    ] {
        set_up_and_told(tag, trusted, granted).await;
    }
}

/// The request service, first-party where `trusted` names it and granted the
/// administrator where `granted`, set up and told over the contract.
async fn set_up_and_told(
    tag: &str,
    trusted: &[crate::plugin::first_party::FirstParty],
    granted: bool,
) {
    let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("identity-contracted-{tag}"));
    let env = config_scratch(&format!("identity-contracted-{tag}"));
    let grants: Vec<_> = granted
        .then(|| the_administrator_granted(&project, None))
        .into_iter()
        .collect();
    let http = Fake::by_path_in_turn(vec![
        (
            crate::test_support::media::identity("startup_completed"),
            vec![crate::test_support::media::answered(&true)],
        ),
        (
            crate::test_support::media::identity("replace_admin_password"),
            vec![crate::test_support::media::taken()],
        ),
        (
            "/v1/initialized",
            vec![
                Answer::reply(200, "false"),
                Answer::reply(200, "false"),
                Answer::reply(200, "true"),
            ],
        ),
        ("/v1/establish", vec![Answer::reply(204, "")]),
        ("/v1/configure_identity", vec![Answer::reply(204, "")]),
        ("/v1/minted_as", vec![Answer::reply(200, r#""Seerr""#)]),
        (
            super::media_serve_at("mint"),
            vec![Answer::reply(200, r#""minted""#)],
        ),
        (
            super::media_serve_at("filed_as"),
            vec![Answer::reply(200, r#"["minted"]"#)],
        ),
        (
            "/v1/telling",
            vec![Answer::reply(
                200,
                r#"{"enabled":false,"occasions":[],"others":false}"#,
            )],
        ),
        ("/v1/tell", vec![Answer::reply(204, "")]),
    ]);
    let ctx = contracted_identity_ctx(&project, &env, true, http.clone());

    let (wirings, records) = identity_over(
        &ctx,
        &beside_contracted_requests(&project, trusted, &grants),
    )
    .await;

    let states: Vec<&State> = wirings.iter().map(|wiring| &wiring.state).collect();
    assert_eq!(
        states,
        vec![&State::Wired, &State::Wired, &State::Wired],
        "{tag}: {wirings:?}"
    );
    let asked = http.requests();
    let at = |op: &str| format!("{CONTRACTED_REQUESTS_AT}{op}");
    assert!(
        asked.iter().any(|one| one.url == at("configure_identity")
            && one.body.as_deref().is_some_and(|body| {
                body.contains(r#""api-key":"minted""#) && !body.contains(ADMINISTRATOR)
            })),
        "{asked:?}"
    );
    let first = asked.iter().find(|one| {
        one.url.starts_with(CONTRACTED_REQUESTS_AT) && one.body.as_deref() != Some("{}")
    });
    assert!(
        first.is_some_and(|one| one.url == at("establish")
            && one
                .body
                .as_deref()
                .is_some_and(|body| body.contains(ADMINISTRATOR))),
        "establish is told before anything else, with the administrator: {asked:?}"
    );
    assert!(asked.iter().any(|one| one.url == at("tell")), "{asked:?}");
    assert!(
        !asked.iter().any(|one| one.url.contains("/api/v1/")),
        "{asked:?}"
    );
    assert!(records
        .entry(CONTRACTED_REQUESTS, crate::seed::TELLING)
        .is_some());
    assert!(records.entry("seerr", crate::seed::TELLING).is_none());
}

/// **A request service speaking `request.intake` that cannot be asked over it, or that
/// the trust gate keeps the administrator's password from, is asked nothing.** Neither a
/// first-party one holding no key nor a third-party one granted no administrator, or one
/// held as another service's, is set up, told or sent the administrator's password, over
/// the contract or any other way; the third-party one's sign-in through the server is
/// reported `not-granted`, with the grant that cures it.
#[tokio::test]
async fn a_contracted_request_service_unreachable_or_untrusted_is_asked_nothing() {
    for (tag, trusted, keyed, elsewhere) in [
        ("unkeyed", &first_party("intake")[..], false, None),
        ("untrusted", &[][..], true, None),
        ("granted-elsewhere", &[][..], true, Some("another")),
    ] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("identity-contracted-{tag}"));
        let env = config_scratch(&format!("identity-contracted-{tag}"));
        let http = household(true, false);
        let ctx = contracted_identity_ctx(&project, &env, keyed, http.clone());

        let grants: Vec<_> = elsewhere
            .map(|of| the_administrator_granted(&project, Some(of)))
            .into_iter()
            .collect();
        let fillers = beside_contracted_requests(&project, trusted, &grants);
        let server = crate::app::targets::MediaServer::of(&fillers);
        assert_eq!(
            server.as_ref().and_then(crate::test_support::asker),
            (!trusted.is_empty()).then_some(CONTRACTED_REQUESTS),
            "{tag}"
        );

        let (wirings, records) = identity_over(&ctx, &fillers).await;

        let asked = http.requests();
        let setting = server.map(|one| one.setting).unwrap_or_default();
        let withheld: Vec<&Wiring> = wirings
            .iter()
            .filter(|one| one.connection != ADMINISTRATOR_SET_UP)
            .collect();
        let not_granted = State::NotGranted {
            cure: format!("lemonfiber credentials grant intake {setting}"),
            credential: setting,
        };
        assert_eq!(
            withheld
                .iter()
                .map(|one| (one.connection.as_str(), &one.state))
                .collect::<Vec<_>>(),
            if trusted.is_empty() {
                vec![(crate::seed::IDENTITY, &not_granted)]
            } else {
                Vec::new()
            },
            "{tag}: {wirings:?}"
        );
        assert!(
            records
                .entry(CONTRACTED_REQUESTS, crate::seed::TELLING)
                .is_none(),
            "{tag}"
        );
        assert!(
            !asked.iter().any(|one| one.url.contains("/request.intake/")
                || one.url.contains("/api/v1/")
                || (!one.url.contains(":8096")
                    && one
                        .body
                        .as_deref()
                        .is_some_and(|body| body.contains(ADMINISTRATOR)))),
            "{tag}: {asked:?}"
        );
    }
}

/// **What the household is told is read over `request.intake` where the request service
/// speaks it**, against what lemonfiber recorded under that service's own id.
#[tokio::test]
async fn the_household_telling_is_read_over_the_contract_against_its_own_record() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("telling-contracted");
    let env = config_scratch("telling-contracted");
    let http = Fake::by_path_in_turn(vec![(
        "/v1/telling",
        vec![Answer::reply(
            200,
            r#"{"enabled":true,"occasions":[],"others":false}"#,
        )],
    )]);
    let ctx = contracted_identity_ctx(&project, &env, true, http.clone());
    let wanted = crate::seed::said(&crate::seed::wanted_telling());
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(
        CONTRACTED_REQUESTS,
        crate::seed::TELLING,
        &wanted,
        Instant::from_seconds(1_787_875_200),
    );
    super::super::save_baseline(&ctx, &baseline);

    let (requests, recorded) = super::super::managed_telling(
        &ctx,
        &beside_contracted_requests(&project, &first_party("intake"), &[]),
    )
    .await;

    let told = match requests {
        Some(requests) => requests.telling().await.ok(),
        None => None,
    };
    assert_eq!(told.map(|telling| telling.enabled), Some(true));
    assert_eq!(recorded.map(|record| record.value), Some(wanted));
    assert_eq!(
        http.requests()
            .into_iter()
            .map(|one| one.url)
            .collect::<Vec<_>>(),
        vec![format!("{CONTRACTED_REQUESTS_AT}telling")]
    );
}

/// A stack nothing on which fills `request.intake` has no telling to ask about, and no
/// record to hold it to, whatever an earlier run recorded.
#[tokio::test]
async fn without_a_request_service_there_is_no_telling_to_ask_about() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("telling-unfilled");
    let env = config_scratch("telling-unfilled");
    let http = Fake::always(Answer::reply(200, "{}"));
    let ctx = contracted_identity_ctx(&project, &env, true, http.clone());
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(
        "seerr",
        crate::seed::TELLING,
        &crate::seed::said(&crate::seed::wanted_telling()),
        Instant::from_seconds(1_787_875_200),
    );
    super::super::save_baseline(&ctx, &baseline);

    let (requests, recorded) =
        super::super::managed_telling(&ctx, &fillers_at(vec![media_server_svc()], &project)).await;

    assert!(requests.is_none());
    assert!(recorded.is_none());
    assert!(http.requests().is_empty());
}

/// **A third-party request service is asked to be granted the media server's administrator,
/// and the grant is kept and ended as every other.** What its install would carry names the
/// setting the administrator's password is kept under, as the server's, for its ask of the
/// identity source, and a first-party one's names nothing; an update keeps the grant held
/// as it was approved; the grant lapses once it is held as a service the stack does not
/// run, and not while the server holds it.
#[test]
fn a_third_party_request_service_is_granted_the_administrator_as_any_credential() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("identity-contracted-carried");
    let held = the_administrator_granted(&project, None);
    let asking = crate::plugin::Grant {
        at: None,
        ..held.clone()
    };
    let carried = |trusted: &[crate::plugin::first_party::FirstParty]| {
        crate::seed::run::carried(&beside_contracted_requests(&project, trusted, &[]))
            .into_iter()
            .filter(|one| one.capability == crate::app::targets::IDENTITY)
            .map(|one| (one.plugin, one.asks, one.credential, one.of))
            .collect::<Vec<_>>()
    };
    assert!(!held.credential.is_empty());
    assert_eq!(
        carried(&[]),
        vec![(
            "intake".to_owned(),
            CONTRACTED_REQUESTS.to_owned(),
            held.credential.clone(),
            held.of().unwrap_or_default().to_owned()
        )]
    );
    assert!(carried(&first_party("intake")).is_empty());
    assert_eq!(
        crate::app::plugins::granting::renamed(vec![asking], std::slice::from_ref(&held)),
        (Vec::new(), vec![held.clone()])
    );

    let ctx = crate::test_support::a_context().build();
    let lapsing = |grant: crate::plugin::Grant| {
        contracted_requests_stack(&[grant])
            .map(|(manifest, installed)| {
                crate::app::plugins::granting::lapsing(
                    &ctx,
                    &manifest,
                    &installed,
                    &crate::wiring::Chosen::default(),
                )
                .len()
            })
            .unwrap_or_default()
    };
    assert_eq!(lapsing(held.clone()), 0);
    assert_eq!(
        lapsing(crate::plugin::Grant {
            owner: crate::plugin::Owner::Service("gone".to_owned()),
            ..held
        }),
        1
    );
}

/// Where two request services ask the media server for an identity, the one
/// `request.intake` settles on is what signs in through it, whichever is declared first:
/// a third-party one chosen behind a first-party one is carried the administrator and
/// asked a grant for it, and neither is once the first-party one is chosen.
#[test]
fn the_request_service_chosen_among_several_is_the_one_signing_in() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("identity-contracted-chosen");
    let held = the_administrator_granted(&project, None);
    let mut first = contracted("first", "first-requests", "request.intake");
    for placed in &mut first.services {
        placed.asks = vec![crate::plugin::Asking {
            native: None,
            capability: crate::app::targets::IDENTITY.to_owned(),
            each: false,
            files: None,
            media_types: Vec::new(),
        }];
    }
    let carried = |chosen: &str, first_declared: bool| {
        contracted_requests_stack(&[])
            .map(|(manifest, mut installed)| {
                if first_declared {
                    let at = installed.len().saturating_sub(1);
                    installed.insert(at, first.clone());
                } else {
                    installed.push(first.clone());
                }
                let trusted: Vec<_> = crate::test_support::first_party("first")
                    .into_iter()
                    .chain(crate::plugin::first_party::EMBEDDED.iter().copied())
                    .collect();
                let fillers = crate::wiring::Fillers::trusting(
                    &manifest,
                    &installed,
                    &crate::wiring::Chosen::read(Some(&format!("request.intake={chosen}"))),
                    Some(&*project),
                    &trusted,
                );
                crate::seed::run::carried(&fillers)
                    .into_iter()
                    .filter(|one| one.capability == crate::app::targets::IDENTITY)
                    .map(|one| (one.plugin, one.asks, one.credential))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    for first_declared in [true, false] {
        assert_eq!(
            carried(CONTRACTED_REQUESTS, first_declared),
            vec![(
                "intake".to_owned(),
                CONTRACTED_REQUESTS.to_owned(),
                held.credential.clone()
            )],
            "first declared: {first_declared}"
        );
        assert!(
            carried("first-requests", first_declared).is_empty(),
            "first declared: {first_declared}"
        );
    }
}
