//! Claiming an invitation at the door: the decline service asked to set the password the
//! person chose, and their session opened, or a refusal that says more than that no such
//! invitation is open only to whoever holds its secret.

use crate::door;
use door::*;
use lemonfiber_core::ports::service::{ClaimMade, ClaimedAt, Claiming, Claims};
use lemonfiber_testing::guards::{with_decline, Decline};

/// The secret the links of Ana's invitation carry.
const SECRET: &str = "the-claim-on-ana";

/// Its SHA-256, as the record of offers and the decline service keep it.
const HASHED: &str = "4937ceb5cd32fb8486f0e47e678405b43c5893c216c71e1aa81ac11be22a0ddf";

/// A media server holding Ana's account, signing her in where `recognises`.
fn holding(recognises: bool) -> Arc<Fake> {
    let whoever = if recognises {
        recognised()
    } else {
        unrecognised()
    };
    Fake::by_path(vec![
        (media::identity("household"), media::answered(&household())),
        (media::identity("whoever"), whoever),
        (media::identity("standing"), standing()),
    ])
}

/// Where a stack keeps its record of offers.
fn offers_at(ctx: &Ctx) -> PathBuf {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        unreachable!("a stack built here has an env file")
    };
    env.with_file_name("invitations.json")
}

/// A stack named `named` over `transport`, seeded, keeping `offers` as its record of them.
fn keeping_offers(named: &str, transport: Arc<Fake>, offers: &str) -> Ctx {
    let ctx = a_stack(named, transport);
    seeded(&ctx);
    let Ok(()) = fs::write(offers_at(&ctx), offers) else {
        unreachable!("a scratch directory can be written")
    };
    ctx
}

/// The record holding Ana's invitation, claimable by [`SECRET`].
fn invited() -> String {
    format!(
        r#"{{"format":2,"offers":{{"a7f3":{{"offered":"2023-11-14T00:00:00Z","lapses":"2999-01-01T00:00:00Z","claim":"{HASHED}"}}}}}}"#
    )
}

/// The record holding no invitation.
fn no_offers() -> String {
    media::on_offer(&serde_json::json!({}))
}

/// The claim made with [`SECRET`], to its end where `finished`.
fn made(finished: bool) -> Claims {
    Claims {
        claims: vec![ClaimMade {
            token: HASHED.to_owned(),
            account: "a7f3".to_owned(),
            name: "ana".to_owned(),
            at: 1,
            by: ClaimedAt::Page,
            finished,
            not_alone: false,
        }],
        codes: Vec::new(),
    }
}

/// What the door answers `name` choosing `password` with `secret`, and the code it does so
/// under.
async fn chosen(ctx: &Ctx, name: &str, password: &str, secret: &str) -> (door::Answer, String) {
    let (router, _) = door_over(ctx);
    let sent = serde_json::json!({ "name": name, "password": password, "claim": secret });
    let answer = asked(router, "POST", SESSION, &from_here(), &sent.to_string()).await;
    let code = serde_json::from_str::<serde_json::Value>(&answer.body)
        .ok()
        .and_then(|said| said.pointer("/data/code")?.as_str().map(str::to_owned))
        .unwrap_or_default();
    (answer, code)
}

/// A password one character shorter than the least the core takes, built rather than
/// written.
fn too_short() -> String {
    ('a'..='z').take(credential::LEAST - 1).collect()
}

/// The code Ana's claim with [`SECRET`] is refused under where `decline` makes it and the
/// media server signs her in where `recognises`, empty where it opens a session.
async fn refused_under(named: &str, decline: Decline, recognises: bool) -> String {
    let ctx = keeping_offers(named, holding(recognises), &invited());
    let (answer, code) = chosen(
        &with_decline(ctx, &Arc::new(decline)),
        "Ana",
        &hers(),
        SECRET,
    )
    .await;
    assert_eq!(
        code.is_empty(),
        !session(&answer.body).is_empty(),
        "{}",
        answer.body
    );
    code
}

#[tokio::test]
async fn a_claim_on_an_open_invitation_opens_a_session_under_the_accounts_own_name() {
    let transport = holding(true);
    let decline = Arc::new(Decline::default().claiming(Claiming::Claimed, Claims::default()));
    let ctx = with_decline(
        keeping_offers("claim-opens", transport.clone(), &invited()),
        &decline,
    );
    let (router, admitting) = door_over(&ctx);
    let sent = serde_json::json!({ "name": "ANA", "password": hers(), "claim": SECRET });

    let answer = asked(router, "POST", SESSION, &from_here(), &sent.to_string()).await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(decline.presented(), vec![SECRET.to_owned()]);
    let Some(token) = Token::mint(&Chance::exactly(Some(vec![b'q'; 32]))) else {
        unreachable!("bytes of the minting width mint a token")
    };
    assert_eq!(
        admitting
            .carried(&carrying(Some(&session(&answer.body))), &token, None)
            .await,
        Knocking::Known(Caller::Member("a7f3".to_owned()))
    );
    assert!(answer.body.contains("\"ana\""), "{}", answer.body);
    assert!(
        ["claim", "allow", "claimable", "reset"]
            .iter()
            .all(|operation| media::asked(&transport.requests(), operation).is_empty()),
        "the core changed the account itself"
    );
}

/// Whoever does not hold the invitation's secret is answered the same whether the name they
/// give is somebody's or nobody's, and whether that somebody was invited, used it, or never
/// was; and nothing is asked in their name.
#[tokio::test]
async fn whoever_holds_no_secret_learns_nothing_of_who_is_here() {
    let mut said = Vec::new();
    for (named, offers, claims) in [
        ("claim-guess-open", invited(), Claims::default()),
        ("claim-guess-used", no_offers(), made(true)),
        ("claim-guess-none", no_offers(), Claims::default()),
    ] {
        for name in ["ana", "nobody", ""] {
            let decline = Arc::new(Decline::default().claiming(Claiming::Claimed, claims.clone()));
            let ctx = with_decline(keeping_offers(named, holding(true), &offers), &decline);

            let (answer, code) = chosen(&ctx, name, &hers(), "a-guess").await;

            assert_eq!(code, "ADMIT-13");
            assert!(decline.presented().is_empty());
            said.push((answer.status, answer.body));
        }
    }
    said.dedup();
    assert_eq!(said.len(), 1, "{said:?}");
}

/// The secret opens the account it was made for and no other, whatever name comes with it.
#[tokio::test]
async fn a_secret_offered_under_another_name_claims_nothing() {
    let decline = Arc::new(Decline::default().claiming(Claiming::Claimed, Claims::default()));
    let ctx = with_decline(
        keeping_offers("claim-other-name", holding(true), &invited()),
        &decline,
    );

    let (_, code) = chosen(&ctx, "bo", &hers(), SECRET).await;

    assert_eq!(code, "ADMIT-13");
    assert!(decline.presented().is_empty());
}

/// Somebody holding the secret is told that it was used, though the offer has gone from the
/// record since; and where a password was begun with it alone, that it is not certain.
#[tokio::test]
async fn an_invitation_already_used_says_so_to_whoever_holds_its_secret() {
    for (named, finished, refused) in [
        ("claim-used", true, "ADMIT-21"),
        ("claim-begun", false, "ADMIT-25"),
    ] {
        let decline = Decline::default().claiming(Claiming::NotOpen, made(finished));
        let ctx = with_decline(
            keeping_offers(named, holding(true), &no_offers()),
            &Arc::new(decline),
        );

        let (answer, code) = chosen(&ctx, "Ana", &hers(), SECRET).await;

        assert_eq!(code, refused, "{named}");
        assert!(!answer.body.contains("stays open"), "{named}");
        assert!(session(&answer.body).is_empty());
    }
}

/// A password shorter than the least the core takes is refused before anything is
/// asked, naming that least.
#[tokio::test]
async fn a_short_password_is_refused_before_anything_is_asked() {
    let transport = holding(true);
    let ctx = keeping_offers("claim-short", transport.clone(), &invited());

    let (answer, code) = chosen(&ctx, "Ana", &too_short(), SECRET).await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.body);
    assert_eq!(code, "ADMIT-14");
    assert!(
        answer
            .body
            .contains(&format!("at least {} characters", credential::LEAST)),
        "{}",
        answer.body
    );
    assert!(transport.requests().is_empty());
}

#[tokio::test]
async fn each_thing_that_comes_of_a_claim_is_answered_under_its_own_code() {
    for (named, claiming, code) in [
        ("claim-said-claimed", Claiming::Claimed, ""),
        ("claim-said-used", Claiming::Used, "ADMIT-21"),
        ("claim-said-closed", Claiming::NotOpen, "ADMIT-13"),
        (
            "claim-said-short",
            Claiming::TooShort { least: 12 },
            "ADMIT-14",
        ),
        ("claim-said-unchanged", Claiming::Unchanged, "ADMIT-23"),
        ("claim-said-not-alone", Claiming::ClaimedNotAlone, ""),
        ("claim-said-not-certain", Claiming::NotCertain, "ADMIT-25"),
        ("claim-said-earlier", Claiming::Earlier, "ADMIT-26"),
    ] {
        let decline = Decline::default().claiming(claiming, Claims::default());

        assert_eq!(refused_under(named, decline, true).await, code, "{named}");
    }
}

/// A password that was set and a session that did not come of it is never said to be a
/// password that was not set.
#[tokio::test]
async fn a_claim_that_took_and_opened_no_session_says_the_password_stands() {
    let decline = Decline::default().claiming(Claiming::Claimed, Claims::default());

    assert_eq!(
        refused_under("claim-unopened", decline, false).await,
        "ADMIT-21"
    );
}

/// A claim whose answer never came is looked up: made, it opens the session it was for; not
/// made, or nobody saying, it is not known.
#[tokio::test]
async fn a_claim_whose_answer_never_came_is_looked_up_and_never_guessed() {
    let unheard = |claims: Claims| {
        Decline::default()
            .claiming(Claiming::Claimed, claims)
            .refusing(&["claim"])
    };

    assert_eq!(
        refused_under("claim-unheard-made", unheard(made(true)), true).await,
        ""
    );
    assert_eq!(
        refused_under("claim-unheard-begun", unheard(made(false)), true).await,
        ""
    );
    assert_eq!(
        refused_under("claim-unheard-begun-shut", unheard(made(false)), false).await,
        "ADMIT-25",
        "a password that may not have been set is not one that opens the account"
    );
    assert_eq!(
        refused_under("claim-unheard-not-made", unheard(Claims::default()), true).await,
        "ADMIT-25"
    );
    assert_eq!(
        refused_under(
            "claim-unheard-unsaid",
            unheard(made(true)).refusing(&["claims"]),
            true
        )
        .await,
        "ADMIT-25"
    );
}

/// Whoever just chose a password is told where a device may still be signed in, also where the
/// answer that would have said so never came, and nobody else.
#[tokio::test]
async fn a_session_says_that_another_device_may_still_be_signed_in() {
    let unheard = Decline::default()
        .claiming(Claiming::Claimed, made(true))
        .refusing(&["claim"]);
    let claimed = |claiming| Decline::default().claiming(claiming, Claims::default());
    for (named, decline, said) in [
        (
            "claim-beside",
            claimed(Claiming::ClaimedNotAlone),
            Some(true),
        ),
        ("claim-alone", claimed(Claiming::Claimed), None),
        ("claim-beside-unheard", unheard, Some(true)),
    ] {
        let decline = Arc::new(decline);
        let ctx = with_decline(keeping_offers(named, holding(true), &invited()), &decline);

        let (answer, _) = chosen(&ctx, "Ana", &hers(), SECRET).await;

        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let body = serde_json::from_str::<serde_json::Value>(&answer.body).unwrap_or_default();
        let beside = body
            .pointer("/data/not_alone")
            .and_then(serde_json::Value::as_bool);
        assert_eq!(beside, said, "{}", answer.body);
    }
}

/// Where the service, the record or the media server cannot be asked, that is said, and not
/// that the invitation is closed, so nobody is sent to ask for a new one.
#[tokio::test]
async fn what_cannot_be_asked_is_never_said_to_be_closed() {
    let silent = Fake::by_path(vec![(media::identity("household"), media::refusing())]);
    let willing = || Decline::default().claiming(Claiming::Claimed, Claims::default());
    let without_the_service = keeping_offers("claim-no-service", holding(true), &invited());
    let unread = with_decline(
        keeping_offers("claim-no-record", holding(true), "[7]"),
        &Arc::new(willing()),
    );
    let no_server = with_decline(
        keeping_offers("claim-no-server", silent, &invited()),
        &Arc::new(willing()),
    );
    let unsaid = with_decline(
        keeping_offers("claim-unsaid", holding(true), &no_offers()),
        &Arc::new(willing().refusing(&["claims"])),
    );
    for ctx in [without_the_service, unread, no_server, unsaid] {
        let (answer, code) = chosen(&ctx, "Ana", &hers(), SECRET).await;

        assert_eq!(code, "ADMIT-23", "{}", answer.body);
        assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    }
}
