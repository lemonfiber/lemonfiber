mod answered;

use axum::body::Body;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use axum::Router;
use lemonfiber_core::app::{conditions, member_faults, Ctx};
use lemonfiber_core::config::Settings;
use lemonfiber_error::codes::play::{DOOR_UNREADY, NOT_AN_ITEM};
use lemonfiber_error::household::Words;
use lemonfiber_error::{Code, Problem, Remedy};
use lemonfiber_fixtures::scratch::Scratch;

use super::{checked, heard, named, operation, Operation};
use crate::actions::{ACTION, OFFERED};
use crate::routing::Serves;
use crate::spoken::{for_audience, refused, Audience};

/// The route a member's cases are called at.
const TITLE: &str = "/api/held/{id}";

/// What the member asked for, written into the path.
const ASKED: &str = "/api/held/a-title-the-member-typed";

/// What only the operator may read of the refusal: a service's words and a secret.
const UNSAID: &str = "Jellyfin at 172.18.0.4:8096 said token=Zq81xMfK2";

/// A context whose records land in a scratch directory of its own.
fn ctx_at(name: &str) -> Ctx {
    let scratch = Scratch::named(name);
    let dir = scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    lemonfiber_testing::a_context()
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            ..Settings::default()
        })
        .holding(scratch)
        .build()
}

/// A refusal under `code` holding [`UNSAID`], answered to `audience` as the guard
/// answers it, routed as a member's call of [`TITLE`].
fn refusal(code: Code, audience: Audience) -> Response {
    let problem = Problem::new(
        code,
        UNSAID,
        UNSAID,
        Remedy::new("Check the media server").with_detail(UNSAID),
    )
    .with_detail(UNSAID);
    routed(for_audience(
        audience,
        refused(StatusCode::SERVICE_UNAVAILABLE, problem),
    ))
}

/// `response`, routed as a call of [`TITLE`].
fn routed(mut response: Response) -> Response {
    response
        .extensions_mut()
        .insert(operation(&Method::GET, TITLE, ASKED));
    response
}

/// Every word the store holds of the condition for the call of [`TITLE`].
fn held(ctx: &Ctx) -> Option<String> {
    let at = operation(&Method::GET, TITLE, ASKED).0;
    conditions::load(ctx)
        .get(&member_faults::check(&at))
        .filter(|condition| condition.cleared.is_none())
        .map(|condition| {
            format!(
                "{} {} {} {:?}",
                condition.check, condition.summary, condition.meaning, condition.remedies
            )
        })
}

#[test]
fn a_route_is_named_by_its_pattern_and_never_by_what_the_caller_wrote() {
    assert_eq!(
        operation(&Method::GET, TITLE, ASKED),
        Operation(format!("GET {TITLE}"))
    );
}

#[test]
fn an_action_offered_is_named_and_one_not_offered_is_not() {
    let offered = OFFERED.first().copied().unwrap_or_default();
    let unknown = "/api/actions/an-action-the-member-typed";

    assert_eq!(
        operation(&Method::POST, ACTION, &format!("/api/actions/{offered}")),
        Operation(format!("POST /api/actions/{offered}"))
    );
    assert_eq!(
        operation(&Method::POST, ACTION, unknown),
        Operation(format!("POST {ACTION}"))
    );
}

#[test]
fn a_member_meeting_a_fault_raises_its_code_and_operation_and_none_of_their_words() {
    assert!(Words::of(DOOR_UNREADY).fault);
    let ctx = ctx_at("faulted-raised");

    heard(
        &ctx,
        Audience::Household,
        &refusal(DOOR_UNREADY, Audience::Household),
    );

    let said = held(&ctx).unwrap_or_default();
    assert!(said.contains(DOOR_UNREADY.as_str()), "{said}");
    assert!(said.contains(&format!("GET {TITLE}")), "{said}");
    for unsaid in [
        UNSAID,
        "Zq81xMfK2",
        "172.18.0.4",
        "a-title-the-member-typed",
    ] {
        assert!(!said.contains(unsaid), "{unsaid}");
    }
}

#[test]
fn a_member_refused_for_what_they_asked_raises_nothing() {
    assert!(!Words::of(NOT_AN_ITEM).fault);
    let ctx = ctx_at("faulted-theirs");

    heard(
        &ctx,
        Audience::Household,
        &refusal(NOT_AN_ITEM, Audience::Household),
    );

    assert!(conditions::load(&ctx).is_empty());
}

/// A fault told over a store that cannot be kept, or by a call no route named, is told to nobody.
#[test]
fn a_fault_nothing_could_tell_of_is_said_not_to_be_told() {
    let ctx = ctx_at("faulted-untold");
    let met = || refusal(DOOR_UNREADY, Audience::Household);
    assert!(heard(&ctx, Audience::Household, &met()));
    let mut unrouted = met();
    unrouted.extensions_mut().remove::<Operation>();
    assert!(!heard(&ctx, Audience::Household, &unrouted));

    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let store = env.with_file_name("conditions.json");
    assert!(std::fs::remove_file(&store).is_ok() && std::fs::create_dir(&store).is_ok());

    assert!(!heard(&ctx, Audience::Household, &met()));
    assert!(!checked(&ctx, &crate::admission::Knocking::Unconfirmed));
    assert!(heard(&ctx, Audience::Operator, &met()));
}

#[test]
fn the_operator_meeting_a_fault_raises_nothing_here() {
    let ctx = ctx_at("faulted-operator");

    heard(
        &ctx,
        Audience::Operator,
        &refusal(DOOR_UNREADY, Audience::Operator),
    );

    assert!(conditions::load(&ctx).is_empty());
}

#[test]
fn a_members_next_call_of_it_that_succeeds_clears_it() {
    let ctx = ctx_at("faulted-cleared");
    heard(
        &ctx,
        Audience::Household,
        &refusal(DOOR_UNREADY, Audience::Household),
    );
    assert!(held(&ctx).is_some());

    heard(
        &ctx,
        Audience::Household,
        &routed(StatusCode::OK.into_response()),
    );

    assert_eq!(held(&ctx), None);
}

#[test]
fn a_member_answered_neither_success_nor_refusal_clears_nothing() {
    let ctx = ctx_at("faulted-unanswered");
    heard(
        &ctx,
        Audience::Household,
        &refusal(DOOR_UNREADY, Audience::Household),
    );

    heard(
        &ctx,
        Audience::Household,
        &routed(StatusCode::BAD_GATEWAY.into_response()),
    );

    assert!(held(&ctx).is_some());
}

#[tokio::test]
async fn a_routed_call_carries_the_operation_it_was_routed_as() {
    let router: Router = Serves::new()
        .get(TITLE, || async { StatusCode::OK }, &[])
        .with_state(())
        .route_layer(axum::middleware::from_fn(named));
    let request = axum::http::Request::get(ASKED)
        .body(Body::empty())
        .unwrap_or_default();

    let answered = tower::ServiceExt::oneshot(router, request).await.ok();

    assert_eq!(
        answered.and_then(|response| response.extensions().get::<Operation>().cloned()),
        Some(Operation(format!("GET {TITLE}")))
    );
}

/// A household call no route answers carries no operation, so it raises nothing.
#[test]
fn a_member_asking_for_no_route_raises_nothing() {
    let ctx = ctx_at("member-fault-unrouted");

    heard(
        &ctx,
        Audience::Household,
        &StatusCode::NOT_FOUND.into_response(),
    );

    assert!(conditions::load(&ctx).is_empty());
}
