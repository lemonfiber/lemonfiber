//! Taking back out of the indexer search each indexer the core registered and no longer
//! offers, known only by the fingerprint the core keeps for it.

use super::*;
use crate::baseline::Baseline;
use crate::ports::service::{IndexerRemoval, IndexerRemoved};

/// Where the indexer search is asked to take an indexer back out.
const REMOVE_INDEXER: &str = "/lemonfiber/indexer.search/v1/remove_indexer";

/// What the core registered for a source whose plugin is gone.
const GONE: &str = "lemonfiber: removed/trackarr";

/// The field the core keeps the fingerprint of `name`'s key under.
fn kept_as(name: &str) -> String {
    format!("source key: {name}")
}

/// A baseline keeping a fingerprint for each of `names`.
fn keeping(names: &[&str]) -> Baseline {
    let mut baseline = Baseline::new();
    for name in names {
        baseline.record(
            SEARCH,
            &kept_as(name),
            "a-fingerprint",
            crate::instant::Instant::from_seconds(1_793_404_800),
        );
    }
    baseline
}

/// The source answering, the search adding it and answering `removed` to every removal.
fn removing(removed: Answer) -> Arc<Fake> {
    Fake::by_path(vec![
        (
            IDENTITY,
            answered(&Identity {
                name: "An indexer the search already holds".to_owned(),
                version: "1.4.0".to_owned(),
            }),
        ),
        (TORZNAB, answered(&api())),
        (ADD_INDEXER, answered(&IndexerAdded::Unchanged)),
        (REMOVE_INDEXER, removed),
    ])
}

/// Every removal the search was asked.
fn asked_out(http: &Fake) -> Vec<IndexerRemoval> {
    asked_at(&http.requests(), REMOVE_INDEXER)
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("removal")?.clone()).ok())
        .collect()
}

/// The pass over `http`, the search declaring `minor`, recording into `baseline`,
/// rehearsing where `rehearsing`.
async fn passed(
    project: &std::path::Path,
    minor: u32,
    (http, rehearsing): (Arc<Fake>, bool),
    baseline: &mut Baseline,
) -> Vec<Wiring> {
    let fillers = beside(project, minor);
    reaching_over(
        project,
        &fillers,
        (http, rehearsing),
        &[SOURCE, SEARCH],
        baseline,
    )
    .await
}

/// The wiring taking `name` out, where the pass reported one.
fn out(wirings: &[Wiring], name: &str) -> Option<State> {
    wirings
        .iter()
        .find(|one| one.connection.starts_with(name) && one.connection.contains(" out of "))
        .map(|one| one.state.clone())
}

#[tokio::test]
async fn an_indexer_registered_for_a_source_no_longer_offered_is_taken_out_and_forgotten() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-gone");
    let http = removing(answered(&IndexerRemoved::Removed));
    let mut baseline = keeping(&[GONE, NAMED_BY_THE_CORE]);

    let wirings = passed(&project, 5, (http.clone(), false), &mut baseline).await;

    assert_eq!(out(&wirings, GONE), Some(State::TakenBack), "{wirings:?}");
    assert_eq!(
        asked_out(&http),
        [IndexerRemoval {
            dry_run: false,
            name: GONE.to_owned(),
            tag: SOURCE_TAG.to_owned(),
        }]
    );
    assert_eq!(baseline.expected(SEARCH, &kept_as(GONE)), None);
    assert!(
        baseline
            .expected(SEARCH, &kept_as(NAMED_BY_THE_CORE))
            .is_some()
    );
}

#[tokio::test]
async fn only_an_indexer_the_core_keeps_a_fingerprint_for_is_ever_asked_out() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-boundary");
    let http = removing(answered(&IndexerRemoved::Removed));
    let mut baseline = keeping(&[GONE]);
    baseline.record(
        SEARCH,
        "lemonfiber: added by hand",
        "not a fingerprint the core keeps",
        crate::instant::Instant::from_seconds(1_793_404_800),
    );

    let wirings = passed(&project, 5, (http.clone(), false), &mut baseline).await;

    let names: Vec<String> = asked_out(&http).into_iter().map(|one| one.name).collect();
    assert_eq!(names, [GONE], "{wirings:?}");
    assert!(
        baseline
            .expected(SEARCH, "lemonfiber: added by hand")
            .is_some()
    );
}

#[tokio::test]
async fn nothing_is_asked_out_where_every_registered_indexer_is_still_offered() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-offered");
    let http = removing(answered(&IndexerRemoved::Removed));
    let mut baseline = keeping(&[NAMED_BY_THE_CORE]);

    let wirings = passed(&project, 5, (http.clone(), false), &mut baseline).await;

    assert!(asked_out(&http).is_empty(), "{wirings:?}");
    assert_eq!(wirings.len(), 1, "{wirings:?}");
}

#[tokio::test]
async fn a_rehearsal_asks_to_change_nothing_and_keeps_the_fingerprint() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-rehearsed");
    let http = removing(answered(&IndexerRemoved::Removed));
    let mut baseline = keeping(&[GONE]);

    let wirings = passed(&project, 5, (http.clone(), true), &mut baseline).await;

    assert_eq!(
        out(&wirings, GONE),
        Some(State::WouldTakeBack),
        "{wirings:?}"
    );
    assert!(asked_out(&http).iter().all(|one| one.dry_run));
    assert!(baseline.expected(SEARCH, &kept_as(GONE)).is_some());
}

#[tokio::test]
async fn an_indexer_already_gone_is_forgotten() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-absent");
    let http = removing(answered(&IndexerRemoved::Absent));
    let mut baseline = keeping(&[GONE]);

    let wirings = passed(&project, 5, (http, false), &mut baseline).await;

    assert_eq!(
        out(&wirings, GONE),
        Some(State::AlreadyWired),
        "{wirings:?}"
    );
    assert_eq!(baseline.expected(SEARCH, &kept_as(GONE)), None);
}

#[tokio::test]
async fn one_the_search_holds_without_the_tag_is_left_and_the_fingerprint_kept() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-untagged");
    let http = removing(answered(&IndexerRemoved::Untagged));
    let mut baseline = keeping(&[GONE]);

    let wirings = passed(&project, 5, (http, false), &mut baseline).await;

    assert!(
        matches!(out(&wirings, GONE), Some(State::Unmatched { reason })
            if reason.contains("did not add")),
        "{wirings:?}"
    );
    assert!(baseline.expected(SEARCH, &kept_as(GONE)).is_some());
}

#[tokio::test]
async fn a_search_that_cannot_take_one_out_is_said_to_still_hold_it_with_the_cure() {
    for (minor, answer, updates) in [
        (4, answered(&IndexerRemoved::Removed), true),
        (5, refused(Kind::NotKnown), true),
        (5, refused(Kind::Unsupported), false),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("removing-unsupported");
        let http = removing(answer);
        let mut baseline = keeping(&[GONE]);

        let wirings = passed(&project, minor, (http.clone(), false), &mut baseline).await;

        let wiring = wirings
            .iter()
            .find(|one| one.connection.starts_with(GONE))
            .cloned();
        assert!(
            matches!(&wiring, Some(Wiring { state: State::Skipped { reason }, severity: Severity::Warning { remediation, .. }, .. })
                if reason.contains("still holds") && reason.contains(SEARCH)
                    && remediation.contains("update the") == updates
                    && remediation.contains("take ") != updates),
            "{wirings:?}"
        );
        assert_eq!(asked_out(&http).is_empty(), minor < 5);
        assert!(baseline.expected(SEARCH, &kept_as(GONE)).is_some());
    }
}

#[tokio::test]
async fn a_search_that_cannot_be_asked_or_does_not_answer_keeps_the_fingerprint() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-unasked");
    let http = removing(answered(&IndexerRemoved::Removed));
    let mut baseline = keeping(&[GONE]);

    let fillers = beside(&project, 5);
    let unasked = reaching_over(
        &project,
        &fillers,
        (http.clone(), false),
        &[SOURCE],
        &mut baseline,
    )
    .await;

    assert!(
        matches!(out(&unasked, GONE), Some(State::Skipped { reason })
            if reason.contains("later run")),
        "{unasked:?}"
    );

    let silent = removing(refused(Kind::Unavailable));
    let quiet = passed(&project, 5, (silent, false), &mut baseline).await;

    assert!(
        matches!(out(&quiet, GONE), Some(State::Skipped { .. })),
        "{quiet:?}"
    );
    assert!(baseline.expected(SEARCH, &kept_as(GONE)).is_some());
    assert!(asked_out(&http).is_empty());
}

#[tokio::test]
async fn a_source_left_to_the_operator_is_asked_nothing_and_stays_registered() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("removing-unmanaged");
    let http = removing(answered(&IndexerRemoved::Removed));
    let mut baseline = keeping(&[NAMED_BY_THE_CORE]);
    let fillers = beside(&project, 5).leaving([SOURCE.to_owned()].into());

    let wirings = reaching_over(
        &project,
        &fillers,
        (http.clone(), false),
        &[SOURCE, SEARCH],
        &mut baseline,
    )
    .await;

    assert!(wirings.is_empty(), "{wirings:?}");
    assert!(http.requests().is_empty(), "{:?}", http.requests());
    assert!(
        baseline
            .expected(SEARCH, &kept_as(NAMED_BY_THE_CORE))
            .is_some()
    );
}
