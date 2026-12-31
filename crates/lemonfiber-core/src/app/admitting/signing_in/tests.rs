use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_fixtures::household::Recognising;
use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::typing::Typing;

use super::{signed_in, Offered};
use crate::app::admitting::{admitted, Admitted, Answer, Asked, AtHand, Coded};
use crate::app::members::Stands;
use crate::app::{Ctx, Outcome};
use crate::error::codes::admit::{CHOOSE_FIRST, NOT_THE_PASSWORD, RESET_UNFINISHED, UNCONFIRMED};
use crate::error::Problem;
use crate::ports::service::Household;
use crate::test_support::{a_context, a_password};

/// A household whose one account stands as `stands` with it.
struct Standing {
    household: Arc<Recognising>,
    stands: Stands,
}

#[async_trait]
impl AtHand for Standing {
    async fn now(&self, _: &Ctx) -> Option<Arc<dyn Household>> {
        Some(Arc::clone(&self.household) as Arc<dyn Household>)
    }

    async fn stands(&self, _: &Ctx, _: &str) -> Stands {
        self.stands
    }
}

/// What somebody offering a name and a password at the door is answered, where the media
/// server takes the pair for `known` and that account stands as `stands`.
async fn at_the_door(known: Option<&str>, stands: Stands) -> Result<Admitted, Box<Problem>> {
    let household = known.map_or_else(Recognising::knowing_nobody, Recognising::knowing);
    let ctx = a_context()
        .build()
        .with_random(Arc::new(Chance::cycling()))
        .with_household(Arc::new(Standing { household, stands }))
        .with_asking(Typing::answering_each(vec![a_password()]));
    let offered = Offered {
        name: Some("ana".to_owned()),
        claim: None,
        peer: None,
    };
    signed_in(&ctx, &offered).await
}

/// A one-time code is the account's password at the media server, and still opens nothing
/// here: whoever typed it is sent to choose a password of their own.
#[tokio::test]
async fn a_one_time_code_opens_no_session() {
    let answered = at_the_door(Some("a7f3"), Stands::OnlyInvited).await;

    assert_eq!(
        answered.err().map(|refused| refused.code),
        Some(CHOOSE_FIRST)
    );
}

/// A password that still works after a reset that was not finished opens nothing here, and is not
/// called a one-time code: whoever typed it is sent to whoever finishes the reset.
#[tokio::test]
async fn a_password_from_before_an_unfinished_reset_is_no_one_time_code() {
    let refused = at_the_door(Some("a7f3"), Stands::Unfinished).await.err();

    assert_eq!(
        refused.as_ref().map(|refused| refused.code),
        Some(RESET_UNFINISHED)
    );
    let said = refused.map(|refused| format!("{} {}", refused.summary, refused.meaning));
    assert!(said.is_some_and(|said| !said.contains("code")));
}

/// Whoever does not hold the account's password is answered the same whether the name is
/// nobody's, somebody's, or somebody's who was only invited.
#[tokio::test]
async fn a_wrong_password_says_nothing_of_who_was_invited() {
    let nobody = at_the_door(None, Stands::In).await.err();
    for stands in [
        Stands::OnlyInvited,
        Stands::Unfinished,
        Stands::RanOut,
        Stands::NotKnown,
    ] {
        assert_eq!(at_the_door(None, stands).await.err(), nobody);
    }
    assert_eq!(nobody.map(|refused| refused.code), Some(NOT_THE_PASSWORD));
    assert_eq!(
        at_the_door(Some("a7f3"), Stands::RanOut).await.err(),
        at_the_door(None, Stands::In).await.err()
    );
}

/// Where nothing says whether the password is one of their own, nobody is let in on it.
#[tokio::test]
async fn somebody_it_cannot_be_told_of_is_not_let_in() {
    let answered = at_the_door(Some("a7f3"), Stands::NotKnown).await;

    assert_eq!(
        answered.err().map(|refused| refused.code),
        Some(UNCONFIRMED)
    );
}

#[tokio::test]
async fn a_member_with_a_password_of_their_own_is_let_in() {
    let answered = at_the_door(Some("a7f3"), Stands::In).await;

    assert!(answered.is_ok(), "{answered:?}");
}

/// A sign-in at the media server needs a name of its own, so a machine that draws none lets
/// nobody in.
#[tokio::test]
async fn nobody_is_let_in_where_no_name_can_be_drawn_for_the_sign_in() {
    let household = Recognising::knowing("a7f3");
    let standing = Standing {
        household,
        stands: Stands::In,
    };
    let ctx = a_context()
        .build()
        .with_random(Arc::new(Chance::exactly(None)))
        .with_household(Arc::new(standing))
        .with_asking(Typing::answering_each(vec![a_password()]));
    let offered = Offered {
        name: Some("ana".to_owned()),
        claim: None,
        peer: None,
    };

    let answered = signed_in(&ctx, &offered).await;

    assert_eq!(
        answered.err().map(|refused| refused.code),
        Some(NOT_THE_PASSWORD)
    );
}

/// Whoever signs in at a connected server, with a password or by a code, comes back on that
/// session as long as that server is the one that stands.
#[tokio::test]
async fn who_signs_in_at_a_connected_server_comes_back_on_that_session() {
    let household = Recognising::by_code("a7f3");
    household.approve();
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("signing-in-connected");
    let env = scratch.join(".env");
    let mut ctx = a_context()
        .holding(scratch)
        .build()
        .with_random(Arc::new(Chance::cycling()))
        .with_household(Arc::new(Standing {
            household,
            stands: Stands::In,
        }))
        .with_asking(Typing::answering_each(vec![a_password()]));
    ctx.settings.env_file = Some(env);
    crate::test_support::connected_as(&ctx, "jellyfin");
    let theirs = crate::app::targets::connected::recorded(&ctx);
    let theirs = theirs.ok().flatten().map(|one| one.server.id);
    let offered = Offered {
        name: Some("ana".to_owned()),
        claim: None,
        peer: None,
    };
    let code = |waiting| Coded {
        session: None,
        from: None,
        waiting,
    };

    let by_password = signed_in(&ctx, &offered).await.map(|one| one.token);
    let by_password = by_password.unwrap_or_else(|why| unreachable!("{}", why.summary));
    let waiting = match admitted(&ctx, Asked::Code(code(None))).await {
        Ok(Outcome::Admitting(Answer::SignInCode(code))) => code.waiting,
        other => unreachable!("{other:?}"),
    };
    let by_code = match admitted(&ctx, Asked::Code(code(Some(waiting)))).await {
        Ok(Outcome::Admitting(Answer::Admission(opened))) => opened.token,
        other => unreachable!("{other:?}"),
    };

    let sessions = &ctx.admitting.sessions;
    for (server, held) in [(theirs.as_deref(), true), (None, false)] {
        sessions.only_at(server).await;
        for token in [&by_password, &by_code] {
            let opened = sessions.opened_for(Some(token), ctx.seams.clock.now());
            assert_eq!(opened.await.is_some(), held, "{server:?}");
        }
    }
}
