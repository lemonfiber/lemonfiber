//! A code whose adapter cannot be handed it, or cannot have it taken back.

use std::sync::OnceLock;

use super::*;
use crate::ports::http::Response;

/// Put a directory where the adapter of `at` reads its upstream's credentials.
fn blocked(at: &Path) {
    let _ = std::fs::remove_file(at);
    assert!(std::fs::create_dir_all(at).is_ok());
}

/// Whether the one part of `wirings` failed.
fn failed(wirings: &[crate::seed::Wiring]) -> bool {
    wirings
        .first()
        .is_some_and(|one| matches!(one.state, crate::seed::State::Failed { .. }))
}

/// A code that lapsed or that was entered in time, and that its adapter cannot be handed, fails
/// before the part is claimed.
#[tokio::test]
async fn a_code_whose_upstream_cannot_be_written_again_fails_before_the_claim() {
    for (name, seconds) in [
        ("lapsing", FIRST + u64::from(LAPSES_S)),
        ("handing", FIRST + 10),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-coded-{name}"));
        let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
        let ctx = coded_ctx(&project, http.clone(), seconds, Typing::answering(TYPED));
        entered(&ctx, FIRST);
        blocked(&upstream_json(&ctx));

        let wirings = seeded(&ctx, &project).await;

        assert!(failed(&wirings), "{name}: {wirings:?}");
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
    }
}

/// A code the part was claimed with that cannot be taken back out of its adapter fails, the part
/// claimed.
#[tokio::test]
async fn a_code_that_cannot_be_dropped_once_it_claimed_fails() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-undropped");
    let at: Arc<OnceLock<PathBuf>> = Arc::new(OnceLock::new());
    let blocks = Arc::clone(&at);
    let http = Fake::handing(move |request| {
        let claims = request.url.contains(CLAIM);
        if let Some(at) = blocks.get().filter(|_| claims) {
            blocked(at);
        }
        let body = if claims { "\"ours\"" } else { "\"open\"" }.to_owned();
        Box::pin(std::future::ready(Ok(Response {
            status: 200,
            headers: Vec::new(),
            body,
        })))
    });
    let ctx = coded_ctx(&project, http.clone(), FIRST + 10, Typing::answering(TYPED));
    entered(&ctx, FIRST);
    assert!(at.set(upstream_json(&ctx)).is_ok());

    let wirings = seeded(&ctx, &project).await;

    assert_eq!(asked_at(&http, CLAIM), 1);
    assert!(failed(&wirings), "{wirings:?}");
}
