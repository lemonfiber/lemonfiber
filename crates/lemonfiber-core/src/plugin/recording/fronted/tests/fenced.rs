use super::{answering, engine, failed_at, recorded, source, FRONTED};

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
