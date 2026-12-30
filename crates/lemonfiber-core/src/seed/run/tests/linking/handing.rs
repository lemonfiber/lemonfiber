//! The key the request service finishes its setup with: the gate token for the media
//! server's route where the gate answers for the server, and otherwise a key the server
//! mints, filed under the name the request service files its own under.

use super::*;
use crate::ports::service::Credential;

/// The name the request service files the media server keys it mints under.
const FILED_AS: &str = "Seerr";

/// The key the media server mints for the request service.
const MINTED_KEY: &str = "seerrs-minted";

/// A key the request service minted itself, filed under [`FILED_AS`].
const OWN_KEY: &str = "seerrs-own";

/// The credential `operation` carried in `http`, each time it was asked.
fn carried(http: &Fake, operation: &str) -> Vec<Option<Credential>> {
    requests::told::<IdentitySource>(&http.requests(), operation, "source")
        .into_iter()
        .map(|source| source.credential)
        .collect()
}

/// The administrator's sign-in, as the recorded context holds it.
fn signing_in(http: &Fake) -> bool {
    carried(http, "establish")
        .iter()
        .all(|credential| matches!(credential, Some(Credential::UserPass { .. })))
}

/// A fresh request service, linked where its setup left it, beside a media server that
/// files `filed` under the request service's name and answers each of `beside`.
fn fresh(
    configured: Answer,
    linked: Answer,
    beside: Vec<(&'static str, Vec<Answer>)>,
) -> Arc<Fake> {
    answering(
        &[false, true],
        linked,
        requests::taken(),
        configured,
        beside,
    )
}

/// What a media server minting keys under the request service's name answers: `named`
/// for the name, `filed` for what it files there, and `revoked` for each revoke.
fn minting(named: Answer, filed: &[&str], revoked: Answer) -> Vec<(&'static str, Vec<Answer>)> {
    vec![
        (requests::intake("minted_as"), vec![named]),
        (media::serve("mint"), vec![media::answered(&MINTED_KEY)]),
        (media::serve("filed_as"), vec![media::answered(&filed)]),
        (media::serve("revoke"), vec![revoked]),
    ]
}

/// The keys the media server was asked to revoke in `http`.
fn revoked(http: &Fake) -> Vec<String> {
    media::served(&http.requests(), "revoke")
        .iter()
        .filter_map(|asked| asked.get("key")?.as_str().map(str::to_owned))
        .collect()
}

/// The identity's state in `wirings`.
fn identity(wirings: &[Wiring]) -> Option<State> {
    state_of(wirings, crate::seed::IDENTITY)
}

/// **Through the gate, the setup is finished with the gate token for the server's
/// route.** The gate admits it before the request service is handed it and alone once the
/// request service takes it, so the link that follows finds it held.
#[tokio::test]
async fn through_the_gate_the_setup_is_finished_with_the_gate_token() {
    let (at, gate) = project("handing-gated", &[]);
    let http = fresh(requests::taken(), at_the_gate(&minted()), Vec::new());

    let wirings = seeded(
        "handing-gated",
        &stack(true),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;

    assert_eq!(identity(&wirings), Some(State::Wired));
    assert_eq!(state_of(&wirings, LINK), Some(State::AlreadyWired));
    assert!(signing_in(&http), "{:?}", carried(&http, "establish"));
    assert_eq!(
        carried(&http, "configure_identity"),
        vec![Some(Credential::ApiKey(minted()))]
    );
    assert!(relinked_with(&http).is_empty());
    assert_eq!(accepted(&gate), accepting(&[&minted()]));
}

/// A gate token the request service does not take is withdrawn, and the gate admits what
/// it admitted before.
#[tokio::test]
async fn a_gate_token_not_taken_is_withdrawn() {
    let (at, gate) = project("handing-untaken", &["older"]);
    let http = fresh(requests::refusing(), at_the_gate("older"), Vec::new());

    let wirings = seeded(
        "handing-untaken",
        &stack(true),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;

    assert!(
        matches!(identity(&wirings), Some(State::Failed { .. })),
        "{wirings:?}"
    );
    assert_eq!(accepted(&gate), accepting(&["older"]));
}

/// A gate token that cannot be minted, handed to the gate, or left the only one the gate
/// admits finishes no setup, each said.
#[tokio::test]
async fn a_gate_token_that_cannot_be_handed_finishes_no_setup() {
    let (at, gate) = project("handing-unrandom", &[]);
    let http = fresh(requests::taken(), at_the_gate("x"), Vec::new());
    let wirings = seeded(
        "handing-unrandom",
        &stack(true),
        (&at, &gate),
        &http,
        false,
        false,
    )
    .await;
    assert_eq!(
        identity(&wirings),
        Some(State::Failed {
            detail: crate::secret::NO_RANDOMNESS_FOR_TOKEN.to_owned(),
        })
    );
    assert!(carried(&http, "configure_identity").is_empty());

    let (at, _) = project("handing-unwritable", &[]);
    let gate = Arc::new(media_route(&[]).refusing(&["admit_tokens"]));
    let http = fresh(requests::taken(), at_the_gate("x"), Vec::new());
    let wirings = seeded(
        "handing-unwritable",
        &stack(true),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;
    let detail = match identity(&wirings) {
        Some(State::Failed { detail }) => detail,
        other => format!("{other:?}"),
    };
    assert!(
        detail.starts_with("the tokens could not be handed to the request gate: "),
        "{detail}"
    );
    assert!(carried(&http, "configure_identity").is_empty());

    let (at, _) = project("handing-unretired", &[]);
    let gate = Arc::new(media_route(&["older", &minted()]).refusing(&["admit_tokens"]));
    let http = fresh(requests::taken(), at_the_gate(&minted()), Vec::new());
    let wirings = seeded(
        "handing-unretired",
        &stack(true),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;
    let detail = match identity(&wirings) {
        Some(State::Failed { detail }) => detail,
        other => format!("{other:?}"),
    };
    assert!(
        detail.starts_with("the tokens could not be handed to the request gate: "),
        "{detail}"
    );
    assert_eq!(
        carried(&http, "configure_identity"),
        vec![Some(Credential::ApiKey(minted()))]
    );
}

/// A gate the core cannot ask is handed no token, and finishes no setup.
#[tokio::test]
async fn a_gate_that_cannot_be_asked_finishes_no_setup() {
    let at = lemonfiber_fixtures::scratch::Scratch::new("handing-unasked");
    let http = fresh(requests::taken(), at_the_gate("x"), Vec::new());
    let mut ctx = media::asking(
        recorded_ctx(
            true,
            Some(vec![0xab; crate::secret::SECRET_BYTES]),
            "handing-unasked",
        )
        .with_http(http.clone()),
    );
    ctx.seams.engine = Arc::new(media::running().alongside(REQUESTS.running()));

    let wirings = seeded_with(&ctx, &stack(true), &at).await;

    assert_eq!(
        identity(&wirings),
        Some(State::Failed {
            detail: super::super::super::tokens::UNASKED.to_owned(),
        })
    );
    assert!(carried(&http, "configure_identity").is_empty());
}

/// **Without the gate, the setup is finished with a key the media server mints under the
/// request service's own name.** Once the request service takes it, every other key filed
/// under that name is revoked; the one it holds stays.
#[tokio::test]
async fn without_the_gate_the_setup_is_finished_with_a_minted_key() {
    let (at, gate) = project("handing-minted", &[]);
    let http = fresh(
        requests::taken(),
        at_the_gate("x"),
        minting(
            requests::answered(&FILED_AS),
            &[OWN_KEY, MINTED_KEY],
            media::taken(),
        ),
    );

    let wirings = seeded(
        "handing-minted",
        &stack(false),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;

    assert_eq!(identity(&wirings), Some(State::Wired));
    assert!(signing_in(&http), "{:?}", carried(&http, "establish"));
    assert_eq!(
        carried(&http, "configure_identity"),
        vec![Some(Credential::ApiKey(MINTED_KEY.to_owned()))]
    );
    assert_eq!(
        media::served(&http.requests(), "mint")
            .iter()
            .filter_map(|asked| asked.get("app")?.as_str().map(str::to_owned))
            .collect::<Vec<_>>(),
        vec![FILED_AS.to_owned()]
    );
    assert_eq!(revoked(&http), vec![OWN_KEY.to_owned()]);
}

/// A minted key the request service does not take is revoked again.
#[tokio::test]
async fn a_minted_key_not_taken_is_revoked() {
    for (name, revoking) in [
        ("handing-unminted", media::taken()),
        ("handing-unminted-unrevoked", media::refusing()),
    ] {
        let (at, gate) = project(name, &[]);
        let http = fresh(
            requests::refusing(),
            at_the_gate("x"),
            minting(requests::answered(&FILED_AS), &[OWN_KEY], revoking),
        );

        let wirings = seeded(name, &stack(false), (&at, &gate), &http, true, false).await;

        assert!(
            matches!(identity(&wirings), Some(State::Failed { .. })),
            "{name}: {wirings:?}"
        );
        assert_eq!(revoked(&http), vec![MINTED_KEY.to_owned()], "{name}");
    }
}

/// Stale keys that cannot be listed or revoked leave the identity failed, the key the
/// request service took still held.
#[tokio::test]
async fn stale_keys_that_cannot_be_revoked_are_said() {
    let (at, gate) = project("handing-unlisted", &[]);
    let mut beside = minting(requests::answered(&FILED_AS), &[], media::taken());
    beside.retain(|(path, _)| *path != media::serve("filed_as"));
    beside.push((media::serve("filed_as"), vec![media::refusing()]));
    let http = fresh(requests::taken(), at_the_gate("x"), beside);
    let wirings = seeded(
        "handing-unlisted",
        &stack(false),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;
    assert!(
        matches!(identity(&wirings), Some(State::Failed { .. })),
        "{wirings:?}"
    );
    assert!(revoked(&http).is_empty());

    let (at, gate) = project("handing-unrevoked", &[]);
    let http = fresh(
        requests::taken(),
        at_the_gate("x"),
        minting(
            requests::answered(&FILED_AS),
            &[OWN_KEY, MINTED_KEY],
            media::refusing(),
        ),
    );
    let wirings = seeded(
        "handing-unrevoked",
        &stack(false),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;
    assert!(
        matches!(identity(&wirings), Some(State::Failed { .. })),
        "{wirings:?}"
    );
    assert_eq!(revoked(&http), vec![OWN_KEY.to_owned()]);
}

/// **A request service naming no key of its own is minted none.** Where it answers no
/// name, an empty one or one of lemonfiber's own, its setup is not finished, and the run
/// says so naming it; one that cannot be asked is unreached.
#[tokio::test]
async fn a_request_service_naming_no_key_is_minted_none() {
    let unnamed = "Seerr names no key it files on the media server, so lemonfiber has no name \
                   to mint it one under and its setup is not finished";
    for (name, named) in [
        (
            "handing-unsupported",
            crate::test_support::subtitles::unsupported(),
        ),
        ("handing-empty", requests::answered(&" ")),
        (
            "handing-ours",
            requests::answered(&crate::app_keys::GATE_APP),
        ),
    ] {
        let (at, gate) = project(name, &[]);
        let http = fresh(
            requests::taken(),
            at_the_gate("x"),
            minting(named, &[], media::taken()),
        );

        let wirings = seeded(name, &stack(false), (&at, &gate), &http, true, false).await;

        assert_eq!(
            identity(&wirings),
            Some(State::Skipped {
                reason: unnamed.to_owned(),
            }),
            "{name}"
        );
        assert!(!http.asked_for(media::serve("mint")), "{name}");
        assert!(carried(&http, "configure_identity").is_empty(), "{name}");
    }

    let (at, gate) = project("handing-unanswered", &[]);
    let http = fresh(
        requests::taken(),
        at_the_gate("x"),
        minting(requests::refusing(), &[], media::taken()),
    );
    let wirings = seeded(
        "handing-unanswered",
        &stack(false),
        (&at, &gate),
        &http,
        true,
        false,
    )
    .await;
    assert!(
        matches!(identity(&wirings), Some(State::Failed { .. })),
        "{wirings:?}"
    );
    assert!(!http.asked_for(media::serve("mint")));
}

/// A media server that cannot be asked to mint keys finishes no setup, and says which.
#[tokio::test]
async fn a_media_server_that_cannot_mint_finishes_no_setup() {
    let (at, gate) = project("handing-unkeyed", &[]);
    let http = fresh(
        requests::taken(),
        at_the_gate("x"),
        minting(requests::answered(&FILED_AS), &[], media::taken()),
    );
    let ctx = asking(
        recorded_ctx(
            true,
            Some(vec![0xab; crate::secret::SECRET_BYTES]),
            "handing-unkeyed",
        )
        .with_http(http.clone()),
        &at,
        &gate,
    );
    crate::app::plugins::conformance::witness(
        &ctx,
        media::PLUGIN,
        lemonfiber_contract::capabilities::media::serve::CAPABILITY,
        None,
    )
    .nonconforming("mint", "answered outside its contract in a test");

    let wirings = seeded_with(&ctx, &stack(false), &at).await;

    assert_eq!(
        identity(&wirings),
        Some(State::Skipped {
            reason: "Jellyfin cannot be asked to mint keys over its contract, so the request \
                     service's setup is not finished"
                .to_owned(),
        })
    );
    assert!(!http.asked_for(media::serve("mint")));
}

/// A rehearsal mints nothing and hands the gate nothing, whatever the gate.
#[tokio::test]
async fn a_rehearsal_makes_no_key() {
    for gating in [true, false] {
        let name = if gating {
            "handing-would-gate"
        } else {
            "handing-would-mint"
        };
        let (at, gate) = project(name, &[]);
        let http = fresh(
            requests::taken(),
            at_the_gate("x"),
            minting(requests::answered(&FILED_AS), &[], media::taken()),
        );

        let wirings = seeded(name, &stack(gating), (&at, &gate), &http, true, true).await;

        assert!(
            matches!(identity(&wirings), Some(State::WouldWire { .. })),
            "{name}: {wirings:?}"
        );
        assert!(!http.asked_for(media::serve("mint")), "{name}");
        assert!(accepted(&gate).is_empty(), "{name}");
        assert!(carried(&http, "configure_identity").is_empty(), "{name}");
    }
}
