//! What a household member's call met, told to whoever runs the house where it was a
//! fault of the stack.
//!
//! Each response is named by the operation it was routed as, never by anything the
//! caller wrote in its path: the route's own pattern, and an action by its name where it
//! is one the surface offers. An answer that tells a member of a fault the registry marks
//! one, as a refusal or as what is in the way inside an answer that succeeded, raises that
//! operation's condition with the code and nothing else. Their next call of it that
//! succeeds and tells them of none clears it.

use axum::extract::{MatchedPath, Request};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use lemonfiber_core::app::{Ctx, MemberCall};
use lemonfiber_error::codes::admit::UNCONFIRMED;

use crate::actions::{ACTION, OFFERED};
use crate::admission::Knocking;
use crate::spoken::{Audience, Met};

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

/// What checking who a household member is, before any call of theirs is routed, is
/// observed as.
const CHECKED: &str = "session";

/// What the check of who `knocking` is says of the stack: a member who could not be checked
/// raising it, and one who was clearing it. Whether what it says of the operator being told is so.
pub(crate) fn checked(ctx: &Ctx, knocking: &Knocking) -> bool {
    let met = match knocking {
        Knocking::Unconfirmed => Some(UNCONFIRMED),
        Knocking::Known(caller) if caller.member().is_some() => None,
        Knocking::Known(_) | Knocking::Nobody | Knocking::Held(_) | Knocking::Exposed => {
            return true;
        }
    };
    MemberCall {
        operation: CHECKED,
        met,
    }
    .told(ctx)
}

/// What `response`, answered to `audience`, says of the stack: a fault it told a household
/// member of raised for its operation, whatever status it was answered at, and their call
/// of it that succeeded and told them of none clearing it. Whether what it says of the operator
/// being told is so.
pub(crate) fn heard(ctx: &Ctx, audience: Audience, response: &Response) -> bool {
    if audience != Audience::Household {
        return true;
    }
    let met = response.extensions().get::<Met>().map(|Met(code)| *code);
    let Some(Operation(operation)) = response.extensions().get::<Operation>() else {
        return met.is_none();
    };
    let says = met.is_some() || response.status().is_success();
    !says || MemberCall { operation, met }.told(ctx)
}

#[cfg(test)]
mod tests;
