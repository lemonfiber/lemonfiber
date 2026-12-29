//! The key a source is registered with, kept only as a keyed fingerprint and written over
//! the indexer search's own where it moved.

use super::*;
use crate::baseline::Baseline;

/// Where the baseline keeps the fingerprint of the source's key.
const KEPT: &str = "source key: lemonfiber: sourcing/trackarr";

/// A fingerprint no key the source answers matches.
const EARLIER: &str = "an-earlier-fingerprint";

/// What the pass came to over `http`, the search declaring `minor`, recording into
/// `baseline`, rehearsing where `rehearsing`.
async fn kept_over(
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

/// The fingerprint the baseline keeps for the source.
fn kept(baseline: &Baseline) -> Option<String> {
    baseline.expected(SEARCH, KEPT).map(ToOwned::to_owned)
}

/// The fingerprint of the source's key under the store beside `project`.
fn keyed(project: &std::path::Path) -> Option<String> {
    crate::settings::Stores::beside(&project.join(".env"))
        .secrets
        .keyed(&api().api_key)
}

/// A baseline keeping `fingerprint` for the source.
fn keeping(fingerprint: &str) -> Baseline {
    let mut baseline = Baseline::new();
    baseline.record(
        SEARCH,
        KEPT,
        fingerprint,
        crate::instant::Instant::from_seconds(1_793_404_800),
    );
    baseline
}

/// Whether every indexer handed on was asked to be rekeyed as `rekey` says, and one was.
fn rekeyed(http: &Fake, rekey: bool) -> bool {
    let handed = handed(http);
    !handed.is_empty() && handed.iter().all(|one| one.rekey == rekey)
}

#[tokio::test]
async fn a_source_first_registered_is_rekeyed_and_its_key_kept_only_as_a_keyed_fingerprint() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-first-rekeyed");
    let http = answering(answered(&IndexerAdded::Added));
    let mut baseline = Baseline::new();

    let wirings = kept_over(&project, 4, (http.clone(), false), &mut baseline).await;

    assert!(
        matches!(wirings.as_slice(), [one] if one.state == State::Wired),
        "{wirings:?}"
    );
    assert!(rekeyed(&http, true));
    let fingerprint = kept(&baseline);
    assert!(fingerprint.is_some());
    assert_eq!(fingerprint, keyed(&project));
    assert_ne!(fingerprint.as_deref(), Some(api().api_key.as_str()));
}

#[tokio::test]
async fn a_key_matching_the_one_kept_is_not_rekeyed() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-kept-key");
    let mut baseline = Baseline::new();
    let first = answering(answered(&IndexerAdded::Added));
    let _ = kept_over(&project, 4, (first, false), &mut baseline).await;
    let http = answering(answered(&IndexerAdded::Unchanged));

    let wirings = kept_over(&project, 4, (http.clone(), false), &mut baseline).await;

    assert!(
        matches!(wirings.as_slice(), [one] if one.state == State::AlreadyWired),
        "{wirings:?}"
    );
    assert!(rekeyed(&http, false));
    assert_eq!(kept(&baseline), keyed(&project));
}

#[tokio::test]
async fn a_key_that_moved_is_rekeyed_and_its_fingerprint_kept_in_place_of_the_earlier() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-moved-key");
    let mut baseline = keeping(EARLIER);
    let http = answering(answered(&IndexerAdded::Changed));

    let wirings = kept_over(&project, 4, (http.clone(), false), &mut baseline).await;

    assert!(
        matches!(wirings.as_slice(), [one] if one.state == State::Wired),
        "{wirings:?}"
    );
    assert!(rekeyed(&http, true));
    assert_eq!(kept(&baseline), keyed(&project));
}

#[tokio::test]
async fn a_search_below_the_minor_that_rekeys_is_said_to_perhaps_hold_the_earlier_key() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-unrekeyable");
    let mut baseline = keeping(EARLIER);
    let http = answering(answered(&IndexerAdded::Unchanged));

    let wirings = kept_over(&project, 3, (http.clone(), false), &mut baseline).await;

    assert!(
        matches!(
            wirings.as_slice(),
            [one] if matches!(&one.state, State::Unmatched { reason }
                if reason.contains("earlier key") && reason.contains(SEARCH)
                    && reason.contains(SOURCE) && !reason.contains("the-sources-key"))
        ),
        "{wirings:?}"
    );
    assert!(rekeyed(&http, false));
    assert_eq!(kept(&baseline), keyed(&project));
}

#[tokio::test]
async fn a_rehearsal_asks_for_the_rekey_and_keeps_no_fingerprint() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-rehearsed-rekey");
    let mut baseline = Baseline::new();
    let http = answering(answered(&IndexerAdded::Changed));

    let _ = kept_over(&project, 4, (http.clone(), true), &mut baseline).await;

    assert!(rekeyed(&http, true));
    assert!(handed(&http).iter().all(|one| one.dry_run));
    assert_eq!(kept(&baseline), None);
}

#[tokio::test]
async fn an_indexer_not_taken_keeps_no_fingerprint() {
    for (tag, answer) in [
        ("untagged", answered(&IndexerAdded::Untagged)),
        ("refused", refused(Kind::Refused)),
    ] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("sourcing-untaken-{tag}"));
        let mut baseline = Baseline::new();
        let http = answering(answer);

        let _ = kept_over(&project, 4, (http, false), &mut baseline).await;

        assert_eq!(kept(&baseline), None, "{tag}");
    }
}
