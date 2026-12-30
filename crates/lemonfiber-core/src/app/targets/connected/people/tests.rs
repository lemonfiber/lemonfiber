use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::Contracted;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::super::{permit, recorded, Account};
use super::{NO_ADMINISTRATOR, THERE_BEFORE};
use crate::app::Ctx;
use crate::config::paths::CONNECTED;
use crate::ports::service::{Allowed, Failure, HoldAside, Household, Member};
use crate::test_support::adapted::answered;
use crate::test_support::media::member;

const SERVER: &str = "media-upstream";

const RECORD: &str = r#"{"service":"media-upstream","mark":"a1b2c3",
    "server":{"id":"4815162342","name":"Living room","version":"12.4"},
    "address":"http://192.168.1.20:8096",
    "account":{"name":"lemonfiber-a1b2c3","id":"ours"},
    "line":{"address":"http://host.docker.internal:8096","port":8096,"tls_port":8920},
    "people":[{"name":"bo","id":"7"}]}"#;

/// A connected server answering every call `answer`.
fn connected(tag: &str, answer: Answer) -> (Scratch, Ctx, Arc<Fake>, source::Adapter) {
    let kept = Scratch::new(&format!("connected-people-{tag}"));
    let _ = std::fs::write(kept.join(CONNECTED), RECORD);
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.env_file = Some(kept.join(".env"));
    let fake = Fake::always(answer);
    let adapter = Contracted::new(fake.clone(), "http://127.0.0.1:8080", SERVER, "the-key");
    let Some(permit) = permit(&ctx, SERVER, true) else {
        unreachable!("the record names the server");
    };
    (
        kept,
        ctx,
        fake,
        source::Adapter(adapter.permitted_by(permit)),
    )
}

/// The people the record holds, and the names it holds as begun.
fn written(ctx: &Ctx) -> Option<(Vec<Account>, Vec<String>)> {
    recorded(ctx)
        .ok()
        .flatten()
        .map(|one| (one.people, one.inviting))
}

fn account(name: &str, id: &str) -> Account {
    Account {
        name: name.to_owned(),
        id: id.to_owned(),
    }
}

/// What a hold set aside of an account.
fn aside() -> HoldAside {
    HoldAside {
        provider: "own".to_owned(),
        allowed: 5,
    }
}

/// Whether `answer` left the act to whoever runs the server, as somebody who was there.
fn left<T>(answer: &Result<T, Failure>) -> bool {
    matches!(answer, Err(Failure::LeftToOperator { detail, .. }) if detail == THERE_BEFORE)
}

#[tokio::test]
async fn an_account_made_for_somebody_is_written_down_and_can_be_changed_and_removed() {
    let ana: Member = member("9", "ana", false);
    let (_kept, ctx, _, server) = connected("made", answered(&ana));

    assert!(server.invite("ana", None).await.is_ok());

    assert_eq!(
        written(&ctx),
        Some((vec![account("bo", "7"), account("ana", "9")], Vec::new()))
    );

    let (_kept, ctx, fake, server) = connected("changed", Answer::reply(200, "null"));
    assert!(server.allow("7", &Allowed::default()).await.is_ok());
    assert!(server.suspend("7").await.is_ok());
    assert!(server.unhold("7", &aside()).await.is_ok());
    assert!(server.reset("7", "a-password", false).await.is_ok());
    assert!(server.withdraw("7").await.is_ok());
    assert_eq!(fake.requests().len(), 5);
    assert_eq!(written(&ctx), Some((Vec::new(), Vec::new())));
}

#[tokio::test]
async fn an_account_that_was_there_before_is_never_changed_whatever_it_is_called() {
    let (_kept, ctx, fake, server) = connected("before", Answer::reply(200, "null"));
    let before = written(&ctx);

    for id in ["8", "ours", "bo"] {
        assert!(left(&server.allow(id, &Allowed::default()).await), "{id}");
        assert!(
            left(&server.claimable(id, &Allowed::default()).await),
            "{id}"
        );
        assert!(left(&server.unclaim(id).await), "{id}");
        assert!(left(&server.suspend(id).await), "{id}");
        assert!(left(&server.withdraw(id).await), "{id}");
        assert!(left(&server.reset(id, "a-password", false).await), "{id}");
        assert!(left(&server.unhold(id, &aside()).await), "{id}");
        assert!(left(&server.opens_without_password(id).await), "{id}");
    }
    assert!(left(&server.claim("ana", "a-password", "a-phone").await));

    assert!(fake.requests().is_empty(), "nothing is sent");
    assert_eq!(written(&ctx), before);
}

/// Not even somebody lemonfiber made the account for.
#[tokio::test]
async fn nobody_is_made_an_administrator_with_a_new_password() {
    let (_kept, _ctx, fake, server) = connected("owed", Answer::reply(200, "null"));

    let answer = server.reset("7", "a-password", true).await;

    assert!(
        matches!(answer, Err(Failure::LeftToOperator { detail, .. }) if detail == NO_ADMINISTRATOR)
    );
    assert!(fake.requests().is_empty(), "nothing is sent");
}

#[tokio::test]
async fn an_invitation_the_server_never_answered_is_written_down_as_begun() {
    let (_kept, ctx, _, server) = connected("begun", Answer::went_quiet("no answer"));

    assert!(server.invite("ana", None).await.is_err());

    assert_eq!(
        written(&ctx),
        Some((vec![account("bo", "7")], vec!["ana".to_owned()]))
    );
}

#[tokio::test]
async fn an_invitation_that_never_reached_the_server_names_nobody() {
    let (_kept, ctx, _, server) = connected("unsent", Answer::unreached("refused"));

    assert!(server.invite("ana", None).await.is_err());

    assert_eq!(written(&ctx), Some((vec![account("bo", "7")], Vec::new())));
}
