use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

use super::passed;
use crate::ports::http::Http;

/// A health path that is not a route could name another host once joined to the
/// service's address, so it is never asked at all.
#[tokio::test]
async fn a_health_path_that_is_not_a_route_is_never_asked() {
    let http = Fake::always(Answer::reply(200, ""));
    let ctx = crate::test_support::a_context()
        .build()
        .with_http(Arc::clone(&http) as Arc<dyn Http>);
    for path in ["@evil.example/", "//host"] {
        let mut placed = crate::test_support::a_placed("solver", &[], Some(8191));
        placed.health = Some(path.to_owned());
        let deadline = ctx.seams.clock.now() + Duration::from_secs(30);
        passed(&ctx, Some(&placed), "http://127.0.0.1:8191", deadline).await;
    }
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A service a command tells up is asked nothing until the engine says its own check
/// passes.
#[tokio::test]
async fn a_service_told_up_by_a_command_is_asked_once_the_engine_says_its_check_passes() {
    let http = Fake::always(Answer::reply(200, ""));
    let mut ctx = crate::test_support::a_context()
        .build()
        .with_http(Arc::clone(&http) as Arc<dyn Http>);
    ctx.seams.engine = Arc::new(
        Reporting::holding(
            &["solver"],
            crate::ports::docker::Lifecycle::Running,
            crate::ports::docker::Health::Starting,
        )
        .settling_after(2),
    );
    let mut placed = crate::test_support::a_placed("solver", &[], Some(8191));
    placed.health = Some("/health".to_owned());
    placed.fields.checked = Some(lemonfiber_manifest::container::Checked {
        command: vec!["solver".to_owned(), "--healthy".to_owned()],
        start_s: 60,
    });
    let started = std::time::Instant::now();
    let deadline = ctx.seams.clock.now() + Duration::from_secs(30);

    passed(&ctx, Some(&placed), "http://127.0.0.1:8191", deadline).await;

    assert!(
        started.elapsed() >= super::super::POLL * 2,
        "it waited for the engine's word"
    );
    assert_eq!(http.requests().len(), 1, "{:?}", http.requests());
}
