use lemonfiber_fixtures::serving::CHOSEN;

use super::{FRONTED, answering, engine, failed_at, filing, read, recorded, source};
use crate::ports::program::Unran;

/// The fixture's adapter speaking the curator's contract in place of its own.
fn curating() -> String {
    filing(FRONTED, "movies")
        .replace(
            "speaks      = [\"subtitles.fetch@1\"]",
            "speaks      = [\"library.curate@1\"]",
        )
        .replace(
            "provides    = [\"subtitles.fetch\"]",
            "provides    = [\"library.curate\"]",
        )
}

#[tokio::test]
async fn a_curator_is_recorded_with_its_download_client_answered_where_its_upstream_reaches_it() {
    let at = source("fronted-curating", &curating());
    let serving = engine();
    let _ = read(&at, &serving, &answering(), Some(7)).await;

    let stood: Vec<u16> = serving.stood_in().iter().map(|one| one.port).collect();
    assert_eq!(stood, vec![0], "on a port chosen for it, never 8080 itself");
    assert!(
        serving
            .asked()
            .first()
            .is_some_and(|upstream| upstream.reaching == vec!["conformance-download".to_owned()]),
        "{:?}",
        serving.asked()
    );
    let fences = serving.fences();
    assert_eq!(
        fences.len(),
        2,
        "the upstream's and the adapter's: {fences:?}"
    );
    for fence in &fences {
        assert_eq!(fence.reaching, vec!["conformance-download".to_owned()]);
        assert!(
            fence.env.contains(&format!(
                "LEMONFIBER_FENCE_PASSES=conformance-download:8080:{CHOSEN}"
            )),
            "{:?}",
            fence.env
        );
        assert!(
            fence
                .env
                .contains(&"LEMONFIBER_FENCE_NAMES=jellyfin,jellyfin-adapter".to_owned())
        );
    }
}

#[tokio::test]
async fn an_adapter_whose_cases_hand_its_upstream_a_curator_is_recorded_with_one_answering() {
    let at = source("fronted-curator", FRONTED);
    let serving = engine();
    let _ = recorded(&at, &serving, &answering(), Some(7)).await;

    let stood: Vec<u16> = serving.stood_in().iter().map(|one| one.port).collect();
    assert_eq!(stood, vec![0]);
    let fences = serving.fences();
    assert!(!fences.is_empty());
    assert!(fences.iter().all(|fence| fence.env.contains(&format!(
        "LEMONFIBER_FENCE_PASSES=conformance-curator:58989:{CHOSEN}"
    ))));
    assert_eq!(
        serving
            .asked()
            .first()
            .map(|upstream| upstream.reaching.clone()),
        Some(vec!["conformance-curator".to_owned()])
    );
}

#[tokio::test]
async fn an_adapter_whose_cases_name_no_party_is_recorded_with_nothing_answering_beside_it() {
    let at = source(
        "fronted-no-party",
        &FRONTED
            .replace(
                "speaks      = [\"subtitles.fetch@1\"]",
                "speaks      = [\"download.usenet@1\"]",
            )
            .replace(
                "provides    = [\"subtitles.fetch\"]",
                "provides    = [\"download.usenet\"]",
            ),
    );
    let serving = engine();
    let _ = read(&at, &serving, &answering(), Some(7)).await;

    assert!(serving.stood_in().is_empty());
    assert!(serving.asked().iter().all(|one| one.reaching.is_empty()));
    assert!(serving.fences().iter().all(|fence| {
        fence.reaching.is_empty()
            && !fence
                .env
                .iter()
                .any(|one| one.starts_with("LEMONFIBER_FENCE_PASSES="))
    }));
}

#[tokio::test]
async fn a_curator_whose_download_client_cannot_answer_fails_at_it_and_starts_nothing() {
    let at = source("fronted-client-unanswered", &curating());
    let serving = engine().unanswering(Unran::Refused {
        reason: "no port could be taken to answer on".to_owned(),
    });
    let read = recorded(&at, &serving, &answering(), Some(7)).await;

    assert_eq!(
        failed_at(&read)
            .first()
            .map(|(step, why)| (step.as_str(), why.as_str())),
        Some((
            "download client",
            "the container engine refused the run: no port could be taken to answer on"
        ))
    );
    assert_eq!(serving.stood_in().len(), 1);
    assert!(serving.asked().is_empty());
}
