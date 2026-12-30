//! A search and an ask while the request service is closed to the household.

use super::*;
use crate::error::codes::wish::NOT_READY;
use crate::ports::service::Page;
use crate::test_support::requests::told;
use crate::wishing::fault::{kept, Cause};

/// `ctx`, its request service closed because nothing is recorded of who holds it.
fn closed(ctx: Ctx) -> Ctx {
    let recorded =
        crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE).unwrap_or_default();
    assert!(std::fs::remove_file(recorded).is_ok());
    ctx
}

/// The film 603 as the request service records it.
fn film() -> Route {
    titled_as("603", answered(&Some(rated(None))))
}

/// The one page a search finds, with `next` after it.
fn page(next: Option<u32>) -> Answer {
    answered(&Page {
        titles: Vec::new(),
        next,
    })
}

/// What the request service answers where it refuses lemonfiber's key.
fn key_refused() -> Answer {
    crate::test_support::adapted::refused(lemonfiber_contract::wire::Kind::Unauthorised)
}

/// How many asks the request service was sent.
fn sent(transport: &Transport) -> usize {
    told::<Wish>(&transport.requests(), "ask", "wish").len()
}

/// Whether an ask is kept for approval beside `ctx`'s settings.
fn waits(ctx: &Ctx) -> bool {
    crate::household::run::as_owner::kept(ctx)
        .held_back(Kind::Movies, "603", "a7f3")
        .is_some()
}

/// The codes of the causes kept for the operator in `ctx`.
fn causes(ctx: &Ctx) -> Vec<String> {
    kept(ctx).into_keys().collect()
}

/// **A house that is not ready is never said to be broken.** Whatever the request service does
/// not answer, or refuses the key for, before anything is asked is refused as not ready while
/// it is closed and as not working where lemonfiber holds it, for the same cause, and nothing
/// is asked for.
#[tokio::test]
async fn what_is_not_answered_is_not_ready_while_closed_and_not_working_otherwise() {
    for (name, failing, cause) in [
        ("left", call("left", unavailable()), Cause::AllowanceUnread),
        ("key", call("left", key_refused()), Cause::AllowanceUnread),
        (
            "detail",
            titled_as("603", unavailable()),
            Cause::LookupUnanswered,
        ),
    ] {
        for (state, code_said) in [("closed", "WISH-16"), ("held", "WISH-8")] {
            let transport = house(vec![failing.clone(), film()]);
            let mut ctx = ctx_over(Arc::clone(&transport), &format!("{state}-{name}"));
            if state == "closed" {
                ctx = closed(ctx);
            }

            let refused = asked(&ctx, "Ada", Kind::Movies, "603", &[]).await;

            assert_eq!(
                code(&refused).as_deref(),
                Some(code_said),
                "{name}, {state}"
            );
            assert_eq!(causes(&ctx), [cause.code().as_str()], "{name}, {state}");
            assert_eq!(sent(&transport), 0, "{name}, {state}");
            assert!(!waits(&ctx), "{name}, {state}");
        }
    }
}

#[tokio::test]
async fn a_search_that_is_not_answered_is_not_ready_only_where_no_page_was_read() {
    for (name, answers, code_said) in [
        ("first", vec![unavailable()], "WISH-16"),
        ("later", vec![page(Some(2)), unavailable()], "WISH-8"),
    ] {
        let transport = house(vec![calls("search", answers)]);
        let ctx = closed(ctx_over(Arc::clone(&transport), &format!("search-{name}")));

        let refused = found(&ctx, "Ada", "harbour", None).await;

        assert_eq!(code(&refused).as_deref(), Some(code_said), "{name}");
        assert_eq!(causes(&ctx), [Cause::SearchUnanswered.code().as_str()]);
    }
}

#[tokio::test]
async fn a_closed_request_service_that_cannot_be_reached_is_not_ready() {
    let transport = house(Vec::new());
    let mut ctx = closed(ctx_over(Arc::clone(&transport), "closed-unreached"));
    ctx.seams.engine = Arc::new(media::running());

    let refused = asked(&ctx, "Ada", Kind::Movies, "603", &[]).await;

    assert_eq!(code(&refused).as_deref(), Some("WISH-16"));
    assert_eq!(causes(&ctx), [Cause::RequestsUnreached.code().as_str()]);
    assert_eq!(sent(&transport), 0);
}

/// An ask a closed request service takes is placed as any other.
#[tokio::test]
async fn an_ask_a_closed_request_service_takes_is_placed() {
    let transport = house(vec![call("requesting", account(true)), film()]);
    let ctx = closed(ctx_over(Arc::clone(&transport), "closed-working"));

    let placed = asked(&ctx, "Ada", Kind::Movies, "603", &[]).await;

    assert_eq!(code(&placed), None);
    assert_eq!(sent(&transport), 1);
    assert!(causes(&ctx).is_empty());
}

/// Once an ask may have been placed, and where it is the media server that does not answer,
/// asking is not working also while the request service is closed.
#[tokio::test]
async fn every_other_failure_stays_not_working_while_closed() {
    for (name, failing, cause, asks) in [
        ("ask", call("ask", unavailable()), Cause::AskUntaken, true),
        (
            "household",
            serving("household", unavailable()),
            Cause::HouseholdUnread,
            false,
        ),
    ] {
        let transport = house(vec![failing, call("requesting", account(true)), film()]);
        let ctx = closed(ctx_over(Arc::clone(&transport), &format!("closed-{name}")));

        let refused = asked(&ctx, "Ada", Kind::Movies, "603", &[]).await;

        assert_eq!(code(&refused).as_deref(), Some("WISH-8"), "{name}");
        assert_eq!(causes(&ctx), [cause.code().as_str()], "{name}");
        assert_eq!(sent(&transport) > 0, asks, "{name}");
    }
}

/// The member is told that asking is not ready and what to do, and nothing of why.
#[test]
fn not_ready_is_said_in_the_households_words() {
    assert_eq!(
        NOT_READY
            .declaration()
            .map(crate::error::codes::Declared::household),
        Some(crate::error::codes::Household::Said {
            said: "Asking isn't ready yet. Nothing was searched or asked for.",
            remedy: "Try again a little later.",
        })
    );
}
