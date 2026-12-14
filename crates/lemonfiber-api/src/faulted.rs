//! What a household member's call met, told to whoever runs the house where it was a
//! fault of the stack.
//!
//! Each response is named by the operation it was routed as, never by anything the
//! caller wrote in its path: the route's own pattern, and an action by its name where it
//! is one the surface offers. A member's refusal under a code the registry marks a fault
//! raises that operation's condition with the code and nothing else, and their next call
//! of it that succeeds clears it.

use axum::extract::{MatchedPath, Request};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use lemonfiber_core::app::{Ctx, MemberCall};
use lemonfiber_error::household::Words;

use crate::actions::{ACTION, OFFERED};
use crate::spoken::{Audience, Refused};

/// The operation a response answered, as the surface routes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Operation(pub(crate) String);

/// `request`, routed as `routed`, answered, its response carrying the operation it was
/// routed as.
pub(crate) async fn named(routed: MatchedPath, request: Request, next: Next) -> Response {
    let answered = operation(request.method(), routed.as_str(), request.uri().path());
    let mut response = next.run(request).await;
    response.extensions_mut().insert(answered);
    response
}

/// The operation `method` at the route `routed` is, `path` naming the action where the
/// route is the one every action is asked through and the action is one offered.
pub(crate) fn operation(method: &Method, routed: &str, path: &str) -> Operation {
    let action = (routed == ACTION)
        .then(|| path.rsplit('/').next())
        .flatten()
        .filter(|action| OFFERED.contains(action));
    let at = action.map_or_else(
        || routed.to_owned(),
        |action| ACTION.replace("{action}", action),
    );
    Operation(format!("{method} {at}"))
}

/// What `response`, answered to `audience`, says of the stack: a household member's
/// refusal under a fault's code raised for its operation, and their call of it that
/// succeeded clearing it.
pub(crate) fn heard(ctx: &Ctx, audience: Audience, response: &Response) {
    if audience != Audience::Household {
        return;
    }
    let Some(Operation(operation)) = response.extensions().get::<Operation>() else {
        return;
    };
    match response.extensions().get::<Refused>() {
        Some(Refused(problem)) if Words::of(problem.code).fault => {
            MemberCall {
                operation,
                met: Some(problem.code),
            }
            .observed(ctx);
        }
        None if response.status().is_success() => {
            MemberCall {
                operation,
                met: None,
            }
            .observed(ctx);
        }
        Some(_) | None => {}
    }
}

#[cfg(test)]
mod tests;
