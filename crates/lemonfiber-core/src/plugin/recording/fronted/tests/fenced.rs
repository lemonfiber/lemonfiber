use super::{FRONTED, Proving, answering, engine, failed_at, read_on, recorded, source};

#[tokio::test]
async fn a_refusal_once_both_answer_fails_the_service_at_its_health() {
    let at = source("fronted-refused-at-health", FRONTED);
    let serving = engine().fences_logging(&["fence: refused question api.opensubtitles.com\n"]);
    let http = answering();
    let read = recorded(&at, &serving, &http, Some(7)).await;
    let failed = failed_at(&read);
    assert!(
        failed
            .iter()
            .any(|(step, why)| step == "health" && why.contains("api.opensubtitles.com")),
        "{failed:?}"
    );
}

/// An engine whose containers cannot be asked to hold a fence's rules starts nothing, and the
/// fault is the fence's.
#[tokio::test]
async fn an_engine_that_cannot_run_a_fence_fails_the_service_at_it_and_starts_nothing() {
    let at = source("fronted-unfenced", FRONTED);
    let serving = engine();
    let read = read_on(&at, &serving, answering(), Some(7), &Proving::unreachable()).await;
    let failed = read.as_ref().map(failed_at).unwrap_or_default();
    assert!(
        failed
            .iter()
            .any(|(step, why)| step == "fence" && why.contains("no engine in a test")),
        "{failed:?}"
    );
    assert!(serving.asked().is_empty());
}
