//! The door as the web surface assembles it, over the household the stack holds.
//!
//! `door` proves the door against a household a test hands it. These prove the other
//! half: that the household the door asks is the stack's own media server, reached at
//! the address the stack gives it, and opened from what the stack holds when somebody
//! knocks.

use std::fs;

use crate::door;
use door::*;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::ports::service::{PasswordChanged, PasswordsChanged};

/// A media server that recognises the member, and says their account stands.
fn recognising() -> Arc<Fake> {
    Fake::by_path(vec![
        (media::identity("whoever"), recognised()),
        (media::identity("standing"), standing()),
        (
            media::identity("household"),
            media::answered(&vec![media::member("a7f3", "Ana", true)]),
        ),
    ])
}

/// A media server that recognises nobody.
fn refusing() -> Arc<Fake> {
    Fake::by_path(vec![(media::identity("whoever"), unrecognised())])
}

/// A member's name and password, sent to the door.
async fn knocked(router: axum::Router, password: &str) -> door::Answer {
    asked(
        router,
        "POST",
        SESSION,
        &from_here(),
        &offering_as("ana", password),
    )
    .await
}

#[tokio::test]
async fn a_member_the_media_server_recognises_is_admitted_as_that_member() {
    let transport = recognising();
    let ctx = a_stack("stack-admits", transport.clone());
    seeded(&ctx);
    let (router, admitting) = door_over(&ctx);

    let answer = knocked(router, &hers()).await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(
        transport
            .requests()
            .iter()
            .any(|request| request.url.starts_with("http://127.0.0.1:")
                && request.url.ends_with(media::identity("whoever"))
                && request
                    .body
                    .as_deref()
                    .is_some_and(|sent| sent.contains("\"ana\""))),
        "the name was not offered to the stack's media server"
    );
    let Some(token) = Token::mint(&Chance::exactly(Some(vec![b'q'; 32]))) else {
        unreachable!("bytes of the minting width mint a token")
    };
    assert_eq!(
        admitting
            .carried(&carrying(Some(&session(&answer.body))), &token, None)
            .await,
        Knocking::Known(Caller::Member("a7f3".to_owned()))
    );
    assert_eq!(said(&answer.body, "/data/name"), "Ana");
}

#[tokio::test]
async fn a_member_whose_name_cannot_be_read_is_not_admitted() {
    let ctx = a_stack(
        "stack-unnamed",
        Fake::by_path(vec![
            (media::identity("whoever"), recognised()),
            (media::identity("standing"), standing()),
            (media::identity("household"), media::refusing()),
        ]),
    );
    seeded(&ctx);
    let (router, _) = door_over(&ctx);

    let answer = knocked(router, &hers()).await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
    assert!(session(&answer.body).is_empty());
}

/// The text at `pointer` in an answer's body, or nothing.
fn said(body: &str, pointer: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|answer| {
            answer
                .pointer(pointer)
                .and_then(|at| at.as_str().map(str::to_owned))
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_pair_the_media_server_does_not_recognise_is_refused() {
    let ctx = a_stack("stack-refuses", refusing());
    seeded(&ctx);
    let (router, _) = door_over(&ctx);

    let answer = knocked(router, &nobodys()).await;

    assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
    assert!(session(&answer.body).is_empty());
}

/// The household is opened from the stack when somebody knocks, so a stack seeded
/// while the surface was already serving admits its members from then on.
#[tokio::test]
async fn a_stack_seeded_while_serving_admits_its_members_from_then_on() {
    let ctx = a_stack("stack-seeded-later", recognising());
    let (router, _) = door_over(&ctx);

    let before = knocked(router.clone(), &hers()).await;
    seeded(&ctx);
    let after = knocked(router, &hers()).await;

    assert_eq!(before.status, StatusCode::UNAUTHORIZED, "{}", before.body);
    assert_eq!(after.status, StatusCode::OK, "{}", after.body);
}

/// A lapse no run of this suite reaches: 2999-01-01, in seconds since the Unix epoch.
const FAR_OFF: u64 = 32_472_144_000;

/// Write down that the member's account was offered as an invitation running out at
/// `lapses`, the way inviting them does.
fn offered_until(ctx: &Ctx, lapses: u64) {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        unreachable!("a stack built here has an env file")
    };
    let record =
        format!(r#"{{"format":2,"offers":{{"a7f3":{{"offered":1577664000,"lapses":{lapses}}}}}}}"#);
    let Ok(()) = fs::write(env.with_file_name("invitations.json"), record) else {
        unreachable!("a scratch directory can be written")
    };
}

/// A media server that recognises the member, and whose own record says their password was
/// changed at `changed`, nothing where it never was.
fn recording(changed: Option<u64>) -> Arc<Fake> {
    let changed = PasswordsChanged {
        reaches_back: true,
        changed: changed
            .map(|at| PasswordChanged {
                member: "a7f3".to_owned(),
                at: Some(Instant::from_seconds(at)),
            })
            .into_iter()
            .collect(),
    };
    Fake::by_path(vec![
        (
            media::identity("passwords_changed"),
            media::answered(&changed),
        ),
        (media::identity("whoever"), recognised()),
        (media::identity("standing"), standing()),
        (
            media::identity("household"),
            media::answered(&vec![media::member("a7f3", "Ana", true)]),
        ),
    ])
}

/// An invitation nobody took up before it ran out is refused at the door the way a wrong
/// password is, with nothing having swept the household or taken it back at the media server.
#[tokio::test]
async fn an_invitation_that_ran_out_is_refused_as_a_wrong_password_with_no_sweep() {
    let transport = recording(None);
    let ctx = a_stack("stack-lapsed", transport.clone());
    seeded(&ctx);
    offered_until(&ctx, 1_577_836_800);
    let (router, _) = door_over(&ctx);

    let answer = knocked(router, &hers()).await;

    assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
    assert_eq!(said(&answer.body, "/data/code"), "ADMIT-8");
    let sent = transport.requests();
    assert!(
        ["withdraw", "suspend"]
            .iter()
            .all(|operation| media::asked(&sent, operation).is_empty()),
        "the refusal rested on something being taken back"
    );
}

/// The password an invited account holds before its person chose one is a one-time code: it
/// opens no session, the invitation goes on standing, and the way in is named.
#[tokio::test]
async fn a_one_time_code_opens_no_session_and_leaves_the_invitation_standing() {
    let ctx = a_stack("stack-code", recording(None));
    seeded(&ctx);
    offered_until(&ctx, FAR_OFF);
    let (router, _) = door_over(&ctx);

    let answer = knocked(router, &hers()).await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
    assert_eq!(said(&answer.body, "/data/code"), "ADMIT-22");
    assert!(session(&answer.body).is_empty());
    assert!(offers(&ctx).contains("a7f3"), "the offer was closed");
}

/// Inviting somebody sets the password their account holds, and the media server records that
/// as a change like any other, no later than the offer: nobody is let in on it, and whoever
/// changed the password a second after it is.
#[tokio::test]
async fn the_password_an_invitation_itself_set_is_nobodys_own() {
    let offered = 1_577_664_000;
    for (named, changed, code) in [
        ("stack-own-write", offered, "ADMIT-22"),
        ("stack-theirs", offered + 1, ""),
    ] {
        let ctx = a_stack(named, recording(Some(changed)));
        seeded(&ctx);
        offered_until(&ctx, FAR_OFF);
        let (router, _) = door_over(&ctx);

        let answer = knocked(router, &hers()).await;

        assert_eq!(said(&answer.body, "/data/code"), code, "{}", answer.body);
        assert_eq!(session(&answer.body).is_empty(), !code.is_empty());
    }
}

/// Somebody who chose a password at the media server itself is a member, and the offer is
/// closed so they are never judged against it again.
#[tokio::test]
async fn somebody_whose_password_was_changed_since_is_admitted_and_closes_the_offer() {
    let ctx = a_stack("stack-in-time", recording(Some(1_600_000_000)));
    seeded(&ctx);
    offered_until(&ctx, FAR_OFF);
    let (router, _) = door_over(&ctx);

    let answer = knocked(router, &hers()).await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(!offers(&ctx).contains("a7f3"), "the offer was not closed");
}

/// The record of offers as it is written.
fn offers(ctx: &Ctx) -> String {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        unreachable!("a stack built here has an env file")
    };
    fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default()
}
