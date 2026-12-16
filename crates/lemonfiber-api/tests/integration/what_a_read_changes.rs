//! What a read changes: nothing, because every `GET` is carried out as a rehearsal.

use lemonfiber_api::routing::Route;
use lemonfiber_core::error::codes::rehearse::{CANNOT, NOT_YET};

use crate::reading::{answered, running, stack, world, written, StatusCode, TOKEN_HEADER};

/// `path` with every `{name}` it holds filled in.
fn filled(path: &str) -> String {
    path.split('/')
        .map(|part| if part.starts_with('{') { "a" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

/// Whether `body` is the refusal of a rehearsal.
fn unrehearsable(body: &str) -> bool {
    [CANNOT, NOT_YET]
        .iter()
        .any(|code| body.contains(&format!(r#""code":"{}""#, code.as_str())))
}

#[tokio::test]
async fn no_read_is_refused_for_a_command_that_cannot_be_rehearsed() {
    let carried = written().unwrap_or_default();
    let said = [("host", "127.0.0.1:8471"), (TOKEN_HEADER, carried.as_str())];
    let reads: Vec<Route> = lemonfiber_api::router::served()
        .into_iter()
        .filter(|route| route.method == axum::http::Method::GET)
        .filter(|route| route.path != lemonfiber_api::events::PATH)
        .collect();
    let mut refused = Vec::new();
    let mut answering = 0_usize;
    for route in &reads {
        let path = filled(route.path);
        let seen = answered(world(running(), stack()), &path, &said).await;
        answering += usize::from(
            seen.as_ref()
                .is_some_and(|(status, _)| *status == StatusCode::OK),
        );
        if seen.is_some_and(|(_, body)| unrehearsable(&body)) {
            refused.push(path);
        }
    }

    assert!(refused.is_empty(), "{refused:?}");
    assert!(answering > 0, "no read of {} answered", reads.len());
}
