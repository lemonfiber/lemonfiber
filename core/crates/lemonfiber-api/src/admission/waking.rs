//! The wake secret a browser holds as a cookie, and the two routes it admits.
//!
//! A browser's service worker reads neither the page's memory nor its storage, and it is
//! what the stack wakes. So every sign-in also hands the browser a wake secret drawn
//! beside the session, as a cookie its pages' scripts cannot read. A cookie is a host's
//! rather than an origin's, sent to every port on the host it was set by, and the host
//! the surface is reached at is one the stack serves much else on. So the cookie never
//! carries the session's own secret, and what it carries admits confirming a wake and
//! reading what one said, from the surface's own origin, and nothing else.

use axum::http::header::{ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method};
use axum::response::Response;
use lemonfiber_core::app::admitting::sessions::LASTS;
use lemonfiber_core::app::admitting::{Admitted, Answer};
use lemonfiber_core::app::Outcome;

use crate::actions::ACTION;
use crate::guard::{origin_is_here, Arrived, Binding};
use crate::push_endpoints::A_WAKE;

/// The cookie a browser holds the wake secret in. The prefix holds it to `Secure`,
/// `Path=/` and no `Domain`, so a sibling host can neither plant nor overwrite it.
pub const WAKE_COOKIE: &str = "__Host-lemonfiber-wake";

/// The header a request confirming a wake by the cookie carries, which a page on another
/// origin cannot add without the surface's leave.
pub const WAKE_HEADER: &str = "X-Lemonfiber-Session";

/// What that header says.
pub const WAKE_HEADER_SAYS: &str = "cookie";

/// The fetch metadata header a browser says where a request came from in.
const FETCH_SITE: &str = "sec-fetch-site";

/// What that header says of a request the surface's own page made.
const SAME_ORIGIN: &str = "same-origin";

/// The action a wake is confirmed by.
const WOKEN: &str = "push-woken";

/// The attributes the wake cookie is set with, beside its value and age.
const KEPT_AS: &str = "HttpOnly; Secure; SameSite=Strict; Path=/";

/// Whether the request is one of the two a wake secret may admit.
#[must_use]
pub fn wakeable(method: &Method, path: &str) -> bool {
    (method == Method::POST && filled(ACTION, path) == Some(WOKEN))
        || (method == Method::GET && filled(A_WAKE, path).is_some())
}

/// The one segment `path` fills `route`'s last parameter with, where it is that route.
fn filled<'a>(route: &str, path: &'a str) -> Option<&'a str> {
    let (fixed, _) = route.split_once('{')?;
    path.strip_prefix(fixed)
        .filter(|segment| !segment.is_empty() && !segment.contains('/'))
}

/// The wake secret a request's cookies carry, where they carry one.
#[must_use]
pub fn carried(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == WAKE_COOKIE)
        .map(|(_, value)| value.to_owned())
        .filter(|value| !value.is_empty())
}

/// Whether a request carrying the wake cookie says it came from the surface itself: its
/// `Origin`, where it carries one, is the surface's own, and its `Sec-Fetch-Site`, where
/// it carries one, is `same-origin`.
#[must_use]
pub fn from_the_surface(headers: &HeaderMap, at: &Binding) -> bool {
    let said = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    origin_is_here(said(ORIGIN.as_str()), at)
        && said(FETCH_SITE).is_none_or(|site| site == SAME_ORIGIN)
}

/// Whether a request confirming a wake by the cookie carries the surface's own header.
#[must_use]
pub fn asked_by_the_surface(headers: &HeaderMap) -> bool {
    headers
        .get(WAKE_HEADER)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|said| said == WAKE_HEADER_SAYS)
}

/// The wake secret an answer admitted a session with, where it is a sign-in.
#[must_use]
pub fn drawn(answered: &Result<Outcome, Box<lemonfiber_error::Problem>>) -> Option<String> {
    match answered {
        Ok(Outcome::Admitting(Answer::Admission(Admitted { wake, .. }))) => Some(wake.clone()),
        _ => None,
    }
}

/// `response`, setting the wake cookie to `wake` where the request arrived where nothing
/// between could read it: over the encrypted connection, or from this machine.
#[must_use]
pub fn kept(mut response: Response, wake: Option<String>, arrived: Option<Arrived>) -> Response {
    let private = arrived.is_some_and(|arrived| arrived.private());
    if let Some(wake) = wake.filter(|_| private) {
        let cookie = format!(
            "{WAKE_COOKIE}={wake}; Max-Age={}; {KEPT_AS}",
            LASTS.as_secs()
        );
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            response.headers_mut().append(SET_COOKIE, value);
        }
    }
    response
}

/// `response`, clearing the wake cookie.
#[must_use]
pub fn cleared(mut response: Response) -> Response {
    let cookie = format!("{WAKE_COOKIE}=; Max-Age=0; {KEPT_AS}");
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().append(SET_COOKIE, value);
    }
    response
}

#[cfg(test)]
mod tests;
