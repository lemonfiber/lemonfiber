//! What the wake cookie is read from, what it is set and cleared as, and where it is read.

use std::net::{IpAddr, Ipv4Addr};

use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method};
use axum::response::Response;

use super::{
    asked_by_the_surface, carried, cleared, from_the_surface, kept, wakeable, WAKE_COOKIE,
    WAKE_HEADER,
};
use crate::guard::{Arrived, Binding};

const PORT: u16 = 8471;

fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.append(HeaderName::from_static(*name), value);
        }
    }
    headers
}

fn set(response: &Response) -> Vec<String> {
    response
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .map(str::to_owned)
        .collect()
}

/// Confirming a wake and reading one are the two requests a wake secret may admit.
#[test]
fn only_confirming_a_wake_and_reading_one_are_wakeable() {
    assert!(wakeable(&Method::POST, "/api/actions/push-woken"));
    assert!(wakeable(&Method::GET, "/api/wakes/AAAA"));
    for (method, path) in [
        (Method::GET, "/api/actions/push-woken"),
        (Method::POST, "/api/actions/push-woken/again"),
        (Method::POST, "/api/actions/restore"),
        (Method::POST, "/api/actions/"),
        (Method::POST, "/api/wakes/AAAA"),
        (Method::DELETE, "/api/wakes/AAAA"),
        (Method::GET, "/api/wakes/"),
        (Method::GET, "/api/wakes/AAAA/more"),
        (Method::GET, "/api/push-endpoints"),
        (Method::GET, "/api/status"),
    ] {
        assert!(!wakeable(&method, path), "{method} {path}");
    }
}

/// The wake secret is read from its own cookie among others, and an empty one is none.
#[test]
fn the_wake_secret_is_read_from_its_own_cookie_alone() {
    let among = format!("other=1; {WAKE_COOKIE}=w4k3; last=2");
    assert_eq!(
        carried(&headers(&[("cookie", &among)])).as_deref(),
        Some("w4k3")
    );
    let own = format!("{WAKE_COOKIE}=w4k3");
    let apart = headers(&[("cookie", "other=1"), ("cookie", &own)]);
    assert_eq!(carried(&apart).as_deref(), Some("w4k3"));
    let empty = format!("{WAKE_COOKIE}=");
    for unwoken in [empty.as_str(), "lemonfiber-wake=w4k3", "noequals"] {
        assert_eq!(carried(&headers(&[("cookie", unwoken)])), None, "{unwoken}");
    }
    assert_eq!(carried(&HeaderMap::new()), None);
}

/// A cookie is the surface's own only where neither `Origin` nor `Sec-Fetch-Site` says
/// another site sent it.
#[test]
fn a_request_from_another_origin_or_site_is_not_the_surfaces() {
    let at = Binding::here(PORT);
    let here = format!("http://127.0.0.1:{PORT}");
    assert!(from_the_surface(&HeaderMap::new(), &at));
    assert!(from_the_surface(&headers(&[("origin", &here)]), &at));
    assert!(from_the_surface(
        &headers(&[("origin", &here), ("sec-fetch-site", "same-origin")]),
        &at
    ));
    for (origin, site) in [
        ("https://evil.example", "same-origin"),
        ("http://127.0.0.1:8080", "same-origin"),
        (here.as_str(), "same-site"),
        (here.as_str(), "cross-site"),
        (here.as_str(), "none"),
    ] {
        let sent = headers(&[("origin", origin), ("sec-fetch-site", site)]);
        assert!(!from_the_surface(&sent, &at), "{origin} {site}");
    }
    assert!(!from_the_surface(
        &headers(&[("sec-fetch-site", "cross-site")]),
        &at
    ));
}

/// Only the header the surface's own worker sends, saying `cookie`, asks for a wake.
#[test]
fn only_the_surfaces_own_header_asks_for_a_wake() {
    let named = WAKE_HEADER.to_ascii_lowercase();
    let said = |value: &str| {
        let mut headers = HeaderMap::new();
        if let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(named.as_bytes()),
            HeaderValue::from_str(value),
        ) {
            headers.insert(name, value);
        }
        headers
    };
    assert!(asked_by_the_surface(&said("cookie")));
    assert!(!asked_by_the_surface(&said("token")));
    assert!(!asked_by_the_surface(&HeaderMap::new()));
}

/// The cookie is set where nothing between could read it, with every attribute the
/// contract names, and never over plain HTTP from another machine.
#[test]
fn the_cookie_is_set_only_where_nothing_between_could_read_it() {
    let next_door = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 23));
    let here = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let wake = || Some("w4k3".to_owned());
    let arrived = |from, encrypted| Some(Arrived { from, encrypted });

    for private in [arrived(here, false), arrived(next_door, true)] {
        let said = set(&kept(Response::default(), wake(), private));
        assert_eq!(
            said,
            [format!(
                "{WAKE_COOKIE}=w4k3; Max-Age=43200; HttpOnly; Secure; SameSite=Strict; Path=/"
            )]
        );
    }
    for open in [arrived(next_door, false), None] {
        assert!(set(&kept(Response::default(), wake(), open)).is_empty());
    }
    assert!(set(&kept(Response::default(), None, arrived(here, true))).is_empty());
}

/// Clearing the cookie names it with no value and no age, under the same attributes.
#[test]
fn clearing_the_cookie_leaves_it_no_value_and_no_age() {
    assert_eq!(
        set(&cleared(Response::default())),
        [format!(
            "{WAKE_COOKIE}=; Max-Age=0; HttpOnly; Secure; SameSite=Strict; Path=/"
        )]
    );
}
