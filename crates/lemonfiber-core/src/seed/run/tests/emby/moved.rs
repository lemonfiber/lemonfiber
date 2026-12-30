//! A household that came to Emby from the media server its request service was set up
//! through, and the administrator's password that request service is handed there.

use super::*;
use crate::ports::service::MediaServerLink;
use crate::settings::Shown;

/// Where the gate answers for the media server the household left.
fn left() -> Endpoint {
    Endpoint {
        host: crate::app::gating::SERVICE.to_owned(),
        port: PORT,
        base: "/jellyfin".to_owned(),
    }
}

/// Where the gate answers for Emby.
fn here() -> Endpoint {
    Endpoint {
        base: format!("/{EMBY_API}"),
        ..left()
    }
}

/// A request service set up at the media server the household left, that answers its owner's
/// sign-in with `signed_in` and is pointed at Emby from then on, where Emby answers each
/// replacement of its administrator's password as the next of `changed`.
fn coming(signed_in: Answer, changed: Vec<Answer>) -> Arc<Fake> {
    coming_from(left(), signed_in, changed)
}

/// The same, reaching its media server at `from` before.
fn coming_from(from: Endpoint, signed_in: Answer, changed: Vec<Answer>) -> Arc<Fake> {
    saying(requests::answered(&true), from, signed_in, changed)
}

/// The same, answering whether its owner still has to sign in there with `due`.
fn saying(due: Answer, from: Endpoint, signed_in: Answer, changed: Vec<Answer>) -> Arc<Fake> {
    but(Vec::new(), (due, from, signed_in, changed))
}

/// The same, each route of `first` answered as it says instead.
fn but(
    first: Vec<(&'static str, Vec<Answer>)>,
    (due, from, signed_in, changed): (Answer, Endpoint, Answer, Vec<Answer>),
) -> Arc<Fake> {
    let linked = |at: Endpoint, key: String| requests::answered(&MediaServerLink { at, key });
    let mut routes = first;
    routes.extend([
        (
            media::identity("startup_completed"),
            vec![media::answered(&true)],
        ),
        (media::identity("replace_admin_password"), changed),
        (media::serve("filed_as"), vec![media::answered(&[KEY])]),
        (requests::intake("establish"), vec![signed_in]),
        (requests::intake("owner_due"), vec![due]),
        (
            requests::intake("initialized"),
            vec![requests::answered(&true)],
        ),
        (
            requests::intake("media_server_link"),
            vec![
                linked(from, "a-former-token".to_owned()),
                linked(
                    here(),
                    crate::secret::render(&[0xab; crate::secret::SECRET_BYTES]),
                ),
            ],
        ),
        (
            requests::intake("link_media_server"),
            vec![requests::taken()],
        ),
        (
            requests::intake("telling"),
            vec![requests::answered(&crate::seed::wanted_telling())],
        ),
    ]);
    Fake::by_path_in_turn(routes)
}

/// Both halves of the identity step in `ctx`, on the stack at `at`.
async fn seeded(ctx: &Ctx, at: &std::path::Path) -> Vec<Wiring> {
    seeded_beside(ctx, fillers(at)).await
}

/// As [`seeded`], over `fillers`.
async fn seeded_beside(ctx: &Ctx, fillers: crate::wiring::Fillers) -> Vec<Wiring> {
    seeded_between(ctx, fillers, |_| ()).await
}

/// As [`seeded_beside`], `between` done to the media server once its half is through.
async fn seeded_between(
    ctx: &Ctx,
    fillers: crate::wiring::Fillers,
    between: impl FnOnce(&crate::app::targets::MediaServer) + Send,
) -> Vec<Wiring> {
    let server = crate::app::targets::MediaServer::of(&fillers);
    let admin = super::super::super::identity::seed_media_server_admin(ctx, server.as_ref()).await;
    if let Some(server) = &server {
        between(server);
    }
    super::super::super::seed_request_identity(
        ctx,
        &services(),
        &fillers,
        &crate::baseline::Baseline::new(),
        server.as_ref(),
        admin,
    )
    .await
    .0
}

/// What is sent around a sign-in at a server the request service is at already.
const AROUND_A_SIGN_IN: [&str; 3] = [
    "replace_admin_password",
    "establish",
    "replace_admin_password",
];

/// The same, where the gate accepts no token the request service holds, so it is handed one.
const AROUND_A_SIGN_IN_AND_THE_LINK: [&str; 4] = [
    AROUND_A_SIGN_IN[0],
    AROUND_A_SIGN_IN[1],
    AROUND_A_SIGN_IN[2],
    "link_media_server",
];

/// Whether the request service was handed a password in any `establish` it was sent.
fn password_sent(http: &Fake) -> bool {
    requests::told::<IdentitySource>(&http.requests(), "establish", "source")
        .iter()
        .any(|one| one.credential.is_some())
}

/// The state of the identity among `wirings`.
fn identity(wirings: &[Wiring]) -> Option<&State> {
    wirings
        .iter()
        .find(|one| one.connection == crate::seed::IDENTITY)
        .map(|one| &one.state)
}

/// What became of the administrator's password, among `wirings`.
fn password(wirings: &[Wiring]) -> Option<&State> {
    wirings
        .iter()
        .find(|one| one.connection.contains("administrator password"))
        .map(|one| &one.state)
}

/// What the administrator's password recorded for Emby is owed in `ctx`.
fn owed(ctx: &Ctx, at: &std::path::Path) -> Option<Shown> {
    crate::app::targets::owed_secret(ctx, &server(at)?.setting)
}

/// Each write `http` was sent that hands something over, in the order it was sent.
fn handed(http: &Fake) -> Vec<String> {
    http.requests()
        .iter()
        .filter_map(|one| one.url.rsplit('/').next().map(str::to_owned))
        .filter(|asked| {
            ["replace_admin_password", "link_media_server", "establish"].contains(&asked.as_str())
        })
        .collect()
}

/// **The request service moves with the household.** It is pointed at Emby first, its owner
/// signs in there with a password Emby took just before, and that password is replaced.
#[tokio::test]
async fn the_request_service_is_pointed_at_the_chosen_server_and_its_owner_signed_in_there() {
    let http = coming(requests::taken(), vec![media::taken()]);
    let (at, env) = project("emby-moved");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded(&ctx, &at).await;

    assert_eq!(identity(&wirings), Some(&State::Wired), "{wirings:?}");
    assert_eq!(password(&wirings), Some(&State::Wired), "{wirings:?}");
    assert_eq!(
        handed(&http),
        [
            "replace_admin_password",
            "link_media_server",
            "establish",
            "replace_admin_password"
        ]
    );
    assert_eq!(
        requests::told::<Endpoint>(&http.requests(), "link_media_server", "at"),
        [here()]
    );
    let sources = requests::told::<IdentitySource>(&http.requests(), "establish", "source");
    assert!(
        sources.iter().all(|source| source.protocol.0 == EMBY_API
            && !format!("{:?}", source.credential).contains(RECORDED)),
        "the password handed over was not a new one"
    );
    assert_eq!(owed(&ctx, &at), None);
}

/// A request service set up and reaching no media server at all, as a move cut off part way
/// leaves one, is pointed at Emby and its owner signed in there.
#[tokio::test]
async fn a_request_service_left_reaching_nothing_is_pointed_at_the_chosen_server() {
    let nowhere = Endpoint {
        host: String::new(),
        ..left()
    };
    let http = coming_from(nowhere, requests::taken(), vec![media::taken()]);
    let (at, env) = project("emby-moved-stranded");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded(&ctx, &at).await;

    assert_eq!(identity(&wirings), Some(&State::Wired), "{wirings:?}");
    assert_eq!(
        requests::told::<Endpoint>(&http.requests(), "link_media_server", "at"),
        [here()]
    );
}

/// A request service that reaches Emby itself, from before the gate stood in front, is held to
/// the address it reaches, and is moved to the gate after without a new password.
#[tokio::test]
async fn a_request_service_reaching_the_server_itself_is_asked_about_that_address() {
    let itself = Endpoint {
        host: SERVER.to_owned(),
        port: 8096,
        base: String::new(),
    };
    let http = coming_from(itself, requests::taken(), vec![media::taken()]);
    let (at, env) = project("emby-moved-direct");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded(&ctx, &at).await;

    let asked = requests::told::<IdentitySource>(&http.requests(), "establish", "source");
    assert_eq!(
        asked.iter().map(|one| one.at.clone()).collect::<Vec<_>>(),
        [format!("http://{SERVER}:8096")],
        "{wirings:?}"
    );
    assert_eq!(handed(&http), AROUND_A_SIGN_IN_AND_THE_LINK);
    assert_eq!(
        requests::told::<Endpoint>(&http.requests(), "link_media_server", "at"),
        [here()]
    );
}

/// **A sign-in that did not come back has handed the password over all the same.**
#[tokio::test]
async fn the_password_is_replaced_whatever_the_sign_in_came_to() {
    for (name, signed_in) in [
        ("cut-off", Answer::went_quiet("the connection was cut")),
        ("unanswered", requests::unavailable()),
        (
            "refused",
            media::refused(lemonfiber_contract::wire::Kind::Unauthorised),
        ),
    ] {
        let http = coming(signed_in, vec![media::taken()]);
        let (at, env) = project(&format!("emby-moved-{name}"));
        let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

        let wirings = seeded(&ctx, &at).await;

        assert_ne!(identity(&wirings), Some(&State::Wired), "{name}");
        assert_eq!(password(&wirings), Some(&State::Wired), "{name}");
        assert_eq!(
            handed(&http).last().map(String::as_str),
            Some("replace_admin_password"),
            "{name}"
        );
        assert_eq!(owed(&ctx, &at), None, "{name}");
    }
}

/// **A server that takes no new password is handed to nobody.**
#[tokio::test]
async fn nothing_is_handed_over_where_the_server_takes_no_new_password() {
    let http = coming(requests::taken(), vec![media::refusing()]);
    let (at, env) = project("emby-moved-unreplaceable");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded(&ctx, &at).await;

    assert!(
        matches!(identity(&wirings), Some(State::Skipped { reason }) if reason.contains("could not be replaced")),
        "{wirings:?}"
    );
    assert!(
        matches!(password(&wirings), Some(State::Failed { .. })),
        "{wirings:?}"
    );
    assert_eq!(handed(&http), ["replace_admin_password"]);
}

/// **A password that could not be replaced after the sign-in is owed**, kept as the one in
/// force, and replaced first thing by the next seed.
#[tokio::test]
async fn a_password_owed_another_is_replaced_by_the_next_seed() {
    let unreplaced = coming(requests::taken(), vec![media::taken(), media::refusing()]);
    let (at, env) = project("emby-moved-owed");
    let (ctx, gate) = emby_ctx((&at, env), holding_emby(), unreplaced);

    let first = seeded(&ctx, &at).await;

    assert!(
        matches!(password(&first), Some(State::Failed { .. })),
        "{first:?}"
    );
    assert_eq!(owed(&ctx, &at), Some(Shown::Owed));
    let named: Vec<Shown> =
        crate::doctor::owed::Owes::owed(&crate::settings::run::Handed::of(&ctx))
            .into_iter()
            .map(|(_, owed)| owed)
            .collect();
    assert_eq!(named, [Shown::Owed]);

    let replacing = coming(requests::taken(), vec![media::taken()]);
    let ctx = crate::test_support::gated(ctx.with_http(replacing.clone()), &at, &gate);
    let next = seeded(&ctx, &at).await;

    assert_eq!(password(&next), Some(&State::Wired), "{next:?}");
    assert_eq!(
        handed(&replacing).first().map(String::as_str),
        Some("replace_admin_password")
    );
    assert_eq!(owed(&ctx, &at), None);
}

/// **A server that refuses the password lemonfiber holds is not asked again at every seed**,
/// since each would be a wrong password against the account.
#[tokio::test]
async fn a_replacement_the_server_refuses_is_said_again_and_not_made_again() {
    let refusing = coming(
        requests::taken(),
        vec![
            media::taken(),
            media::refused(lemonfiber_contract::wire::Kind::Unauthorised),
        ],
    );
    let (at, env) = project("emby-moved-refused");
    let (ctx, gate) = emby_ctx((&at, env), holding_emby(), refusing);
    let _ = seeded(&ctx, &at).await;
    assert_eq!(owed(&ctx, &at), Some(Shown::Refused));

    let again = coming(requests::taken(), vec![media::taken()]);
    let ctx = crate::test_support::gated(ctx.with_http(again.clone()), &at, &gate);
    let next = seeded(&ctx, &at).await;

    assert!(handed(&again).is_empty(), "{:?}", handed(&again));
    assert!(
        matches!(password(&next), Some(State::Failed { .. })),
        "{next:?}"
    );
}

/// A rehearsal says where the request service would move from and to, and hands over nothing.
#[tokio::test]
async fn a_rehearsed_move_says_both_ends_and_hands_over_nothing() {
    let http = coming(requests::taken(), vec![media::taken()]);
    let (at, env) = project("emby-moved-rehearsed");
    let (mut ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());
    ctx.dry_run = true;

    let wirings = seeded(&ctx, &at).await;

    assert_eq!(
        identity(&wirings),
        Some(&State::WouldWire {
            yours: Some(crate::seed::reached_at(&left())),
            ours: Some(crate::seed::reached_at(&here())),
        }),
        "{wirings:?}"
    );
    assert!(handed(&http).is_empty());
}

/// The request service's plugin, saying it signs a household in through `through`.
fn signing_in_through(through: &[&str]) -> Option<crate::plugin::Installed> {
    let mut installed = REQUESTS.installed()?;
    for placed in &mut installed.services {
        if placed.fronts.is_some() {
            placed.signs_in_through = Some(through.iter().map(|one| (*one).to_owned()).collect());
        }
    }
    Some(installed)
}

/// **Nothing is moved to a media server nobody could sign in through.** The seed fails it
/// naming both and hands the request service nothing.
#[tokio::test]
async fn a_request_service_that_signs_nobody_in_through_the_chosen_server_fails_and_is_left() {
    for (name, through, fails) in [
        ("another", ["jellyfin"].as_slice(), true),
        ("both", ["jellyfin", "emby"].as_slice(), false),
    ] {
        let http = coming(requests::taken(), vec![media::taken()]);
        let (at, env) = project(&format!("emby-unsigned-{name}"));
        let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

        let wirings = seeded_beside(&ctx, beside_requests(&at, signing_in_through(through))).await;

        let failed = matches!(identity(&wirings), Some(State::Failed { detail })
            if detail.contains("nobody in the household can ask for anything")
                && detail.contains("Seerr") && detail.contains("Emby"));
        assert_eq!(failed, fails, "{name}: {wirings:?}");
        assert_eq!(handed(&http).is_empty(), fails, "{name}");
    }
}

/// Emby chosen beside a media server answering in Jellyfin's API, with the request service
/// signing a household in through Jellyfin alone.
fn beside_one_that_fits(project: &std::path::Path) -> crate::wiring::Fillers {
    let requests = signing_in_through(&["jellyfin"]);
    beside_another(project, requests.into_iter().chain([emby_gate()]))
}

/// Emby chosen beside a media server answering in Jellyfin's API, with `rest` installed too.
fn beside_another(
    project: &std::path::Path,
    rest: impl IntoIterator<Item = crate::plugin::Installed>,
) -> crate::wiring::Fillers {
    let other = crate::test_support::a_contracted_media_server(Some(
        lemonfiber_manifest::ApiKind::Jellyfin.name(),
    ));
    let installed: Vec<_> = embied().into_iter().chain([other]).chain(rest).collect();
    let trusted: Vec<_> = beside_the_bundle(&GATE_TRUSTED)
        .into_iter()
        .chain(crate::test_support::first_party("contracted"))
        .collect();
    let unchosen = crate::wiring::Chosen::default();
    let chosen = unchosen.recorded(&unchosen.with("identity.source", media::MOVED.adapter));
    crate::test_support::stack_fillers_choosing(
        services(),
        &installed,
        (Some(project), &trusted),
        &chosen,
    )
}

/// Where no gate stands between them, a request service has moved only where it reaches a media
/// server installed here: any other address may be the chosen server under another name.
#[tokio::test]
async fn without_a_gate_only_another_installed_media_server_is_one_the_household_left() {
    for (name, elsewhere) in [("another", false), ("elsewhere", true)] {
        let (at, env) = project(&format!("emby-moved-ungated-{name}"));
        let fillers = beside_another(&at, REQUESTS.installed().map(saying_who_is_due));
        let other = fillers
            .services()
            .filter_map(|filler| crate::app::targets::MediaServer::at(&fillers, filler))
            .find(|one| one.id() != SERVER)
            .and_then(|one| one.pairing);
        let Some(other) = other else {
            unreachable!("another media server is installed");
        };
        let host = if elsewhere {
            "elsewhere".to_owned()
        } else {
            other.at.host.clone()
        };
        let from = Endpoint {
            host,
            port: other.at.port,
            base: String::new(),
        };
        let http = but(
            vec![
                (
                    requests::intake("minted_as"),
                    vec![requests::answered(&"Seerr")],
                ),
                (media::serve("mint"), vec![media::answered(&KEY)]),
            ],
            (
                requests::answered(&true),
                from,
                requests::taken(),
                vec![media::taken()],
            ),
        );
        let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

        let wirings = seeded_beside(&ctx, fillers).await;

        let pointed: Vec<Endpoint> = requests::told(&http.requests(), "link_media_server", "at");
        assert_eq!(
            pointed
                .iter()
                .map(|at| at.host.as_str())
                .collect::<Vec<_>>(),
            if elsewhere { vec![] } else { vec![SERVER] },
            "{name}: {wirings:?}"
        );
        assert_eq!(password(&wirings), Some(&State::Wired), "{name}");
    }
}

/// The failure offers the command that chooses each service that would let the household ask.
#[tokio::test]
async fn a_media_server_that_would_let_the_household_ask_is_offered_by_its_command() {
    let http = coming(requests::taken(), vec![media::taken()]);
    let (at, env) = project("emby-unsigned-offered");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded_beside(&ctx, beside_one_that_fits(&at)).await;

    let offered = format!(
        "Choose another: lemonfiber wiring fill identity.source {}",
        crate::test_support::MEDIA_ADAPTER
    );
    assert!(
        matches!(identity(&wirings), Some(State::Failed { detail }) if detail.contains(&offered)),
        "{wirings:?}"
    );
    assert!(handed(&http).is_empty());
}

#[tokio::test]
async fn a_request_service_that_refuses_the_chosen_server_fails_naming_it() {
    let http = coming(
        media::refused(lemonfiber_contract::wire::Kind::Unsupported),
        vec![media::taken()],
    );
    let (at, env) = project("emby-moved-unsupported");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http);

    let wirings = seeded(&ctx, &at).await;

    assert!(
        matches!(identity(&wirings), Some(State::Failed { detail })
            if detail.contains("cannot sign the household in through emby")
                && detail.contains("lemonfiber wiring fill")),
        "{wirings:?}"
    );
    assert_eq!(password(&wirings), Some(&State::Wired), "{wirings:?}");
}

/// A request service that refuses lemonfiber's key as it is asked whether it is set up is
/// signed in as one nobody has set up, and the password it is handed is replaced after.
#[tokio::test]
async fn a_request_service_that_refuses_the_key_is_signed_in_as_a_fresh_one() {
    let refused = media::refused(lemonfiber_contract::wire::Kind::Unauthorised);
    let http = but(
        vec![(
            requests::intake("initialized"),
            vec![refused, requests::answered(&true)],
        )],
        (
            requests::answered(&true),
            left(),
            requests::taken(),
            vec![media::taken()],
        ),
    );
    let (at, env) = project("emby-moved-refusing-the-key");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded(&ctx, &at).await;

    assert_eq!(identity(&wirings), Some(&State::Wired), "{wirings:?}");
    assert_eq!(password(&wirings), Some(&State::Wired), "{wirings:?}");
    assert_eq!(
        handed(&http),
        ["link_media_server", "establish", "replace_admin_password"]
    );
    assert_eq!(owed(&ctx, &at), None);
}

/// A request service that does not say whether it is set up, or that will not be pointed at
/// the chosen server, is handed no password.
#[tokio::test]
async fn no_password_is_handed_where_the_way_to_the_sign_in_is_not_there() {
    for (name, route, answer, sent) in [
        ("unsaid", "initialized", requests::unavailable(), &[][..]),
        (
            "unpointed",
            "link_media_server",
            requests::refusing(),
            &["replace_admin_password", "link_media_server"][..],
        ),
    ] {
        let http = but(
            vec![(requests::intake(route), vec![answer])],
            (
                requests::answered(&true),
                left(),
                requests::taken(),
                vec![media::taken()],
            ),
        );
        let (at, env) = project(&format!("emby-moved-{name}"));
        let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

        let wirings = seeded(&ctx, &at).await;

        assert!(
            matches!(
                identity(&wirings),
                Some(State::Skipped { .. } | State::Failed { .. })
            ),
            "{name}: {wirings:?}"
        );
        assert_eq!(handed(&http), sent, "{name}");
        assert!(!password_sent(&http), "{name}");
        assert_eq!(owed(&ctx, &at), None, "{name}");
    }
}

#[tokio::test]
async fn a_request_service_that_cannot_be_asked_is_not_said_to_sign_nobody_in() {
    let http = coming(requests::taken(), vec![media::taken()]);
    let (at, env) = project("emby-unsigned-stopped");
    let (mut ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());
    ctx.seams.engine = Arc::new(media::running());

    let wirings = seeded_beside(
        &ctx,
        beside_requests(&at, signing_in_through(&["jellyfin"])),
    )
    .await;

    assert_eq!(identity(&wirings), None, "{wirings:?}");
    assert!(handed(&http).is_empty());
}

/// **A sign-in that failed once is not made unnoted by the next seed.** The request service is
/// at the chosen server by then, so nothing moves: it says whether its owner still has to sign
/// in, and is handed a password only where they do.
#[tokio::test]
async fn a_request_service_already_there_is_handed_a_password_only_where_its_owner_is_due() {
    for (name, due, sent, state) in [
        (
            "due",
            requests::answered(&true),
            &AROUND_A_SIGN_IN_AND_THE_LINK[..],
            Some(State::AlreadyWired),
        ),
        (
            "not-due",
            requests::answered(&false),
            &["establish", "link_media_server"][..],
            Some(State::AlreadyWired),
        ),
        ("silent", requests::unavailable(), &[][..], None),
        (
            "untold",
            media::refused(lemonfiber_contract::wire::Kind::Unsupported),
            &[][..],
            None,
        ),
    ] {
        let http = saying(due, here(), requests::taken(), vec![media::taken()]);
        let (at, env) = project(&format!("emby-there-{name}"));
        let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

        let wirings = seeded(&ctx, &at).await;

        assert_eq!(handed(&http), sent, "{name}");
        assert_eq!(password_sent(&http), name == "due", "{name}");
        assert_eq!(password(&wirings).is_some(), name == "due", "{name}");
        assert_eq!(owed(&ctx, &at), None, "{name}");
        match state {
            Some(state) => assert_eq!(identity(&wirings), Some(&state), "{name}"),
            None => assert!(
                matches!(identity(&wirings), Some(State::Skipped { reason })
                    if reason.contains("did not say whether its owner")),
                "{name}: {wirings:?}"
            ),
        }
    }
}

/// An adapter too old to say is taken to need the password, so its sign-in is noted and the
/// password replaced around it.
#[tokio::test]
async fn an_adapter_too_old_to_say_is_taken_to_need_the_password() {
    let http = saying(
        requests::answered(&false),
        here(),
        requests::taken(),
        vec![media::taken()],
    );
    let (at, env) = project("emby-there-old");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());
    let old = REQUESTS.installed().map(|mut installed| {
        for placed in &mut installed.services {
            for spoken in &mut placed.speaks {
                if spoken.starts_with("request.intake@1") {
                    "request.intake@1.3".clone_into(spoken);
                }
            }
        }
        installed
    });

    let wirings = seeded_beside(&ctx, beside_requests(&at, old)).await;

    assert_eq!(handed(&http), AROUND_A_SIGN_IN_AND_THE_LINK, "{wirings:?}");
    assert_eq!(owed(&ctx, &at), None);
}

/// A request service nobody has set up, whose setup is finished as `configured` answers and
/// which says it is set up after that where `finished`.
fn starting(configured: Answer, finished: bool) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (
            media::identity("startup_completed"),
            vec![media::answered(&true)],
        ),
        (
            media::identity("replace_admin_password"),
            vec![media::taken()],
        ),
        (media::serve("filed_as"), vec![media::answered(&[KEY])]),
        (requests::intake("establish"), vec![requests::taken()]),
        (
            requests::intake("initialized"),
            vec![
                requests::answered(&false),
                requests::answered(&false),
                requests::answered(&finished),
            ],
        ),
        (requests::intake("configure_identity"), vec![configured]),
        (
            requests::intake("telling"),
            vec![requests::answered(&crate::seed::wanted_telling())],
        ),
    ])
}

/// **A first setup that does not come through has handed the password over all the same.**
#[tokio::test]
async fn the_password_is_replaced_where_a_first_setup_is_not_finished() {
    for (name, configured, finished) in [
        ("refused", requests::unavailable(), false),
        (
            "unanswered",
            Answer::went_quiet("the connection was cut"),
            false,
        ),
        ("unfinished", requests::taken(), false),
        ("finished", requests::taken(), true),
    ] {
        let http = starting(configured, finished);
        let (at, env) = project(&format!("emby-first-{name}"));
        let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

        let wirings = seeded(&ctx, &at).await;

        assert_eq!(
            identity(&wirings) == Some(&State::Wired),
            finished,
            "{name}: {wirings:?}"
        );
        assert_eq!(
            handed(&http).get(..2),
            Some(&["establish".to_owned(), "replace_admin_password".to_owned()][..]),
            "{name}"
        );
        assert_eq!(password(&wirings), Some(&State::Wired), "{name}");
        assert_eq!(owed(&ctx, &at), None, "{name}");
    }
}

/// **A first setup cut off after its owner signed in leaves the note**, and the next seed
/// replaces the password before anything is handed over.
#[tokio::test]
async fn a_first_setup_cut_off_after_the_sign_in_has_its_password_replaced_first() {
    let http = starting(requests::taken(), true);
    let (at, env) = project("emby-first-cut-off");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());
    let noted = server(&at)
        .and_then(|one| crate::app::targets::note_owed(&ctx, &one.setting, Shown::Owed).ok());
    assert!(noted.is_some());

    let wirings = seeded(&ctx, &at).await;

    assert_eq!(
        handed(&http).get(..3),
        Some(&AROUND_A_SIGN_IN.map(str::to_owned)[..]),
        "{wirings:?}"
    );
    assert_eq!(owed(&ctx, &at), None);
}

/// **A password lemonfiber cannot note is handed to nobody.**
#[tokio::test]
async fn nothing_is_handed_over_where_the_store_holds_no_such_password() {
    let http = starting(requests::taken(), true);
    let (at, env) = project("emby-unnoted");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded_between(&ctx, fillers(&at), |server| {
        let forgotten = crate::app::targets::forget_secret(&ctx, &server.setting, "test");
        assert!(forgotten.is_ok(), "{forgotten:?}");
    })
    .await;

    assert!(
        matches!(identity(&wirings), Some(State::Failed { detail })
            if detail.contains("not signed in with it") && detail.contains("it holds no")),
        "{wirings:?}"
    );
    assert!(handed(&http).is_empty());
}
