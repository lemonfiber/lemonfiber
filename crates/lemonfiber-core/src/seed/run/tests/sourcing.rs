//! Registering each indexer source with the indexer search through `add_indexer`.

use super::*;
use crate::ports::service::{Identity, IndexerAdded, TorznabApi, TorznabIndexer};
use crate::test_support::adapted::{answered, asked_at, refused};
use lemonfiber_contract::wire::Kind;

/// The plugin bringing the indexer source.
const SOURCING: &str = "sourcing";

/// Its service, speaking `indexer.source`.
const SOURCE: &str = "trackarr";

/// The plugin bringing the indexer search.
const SEARCHING: &str = "searching";

/// Its service, speaking `indexer.search`.
const SEARCH: &str = "indexer";

/// Where the source is asked its name.
const IDENTITY: &str = "/lemonfiber/indexer.source/v1/identity";

/// Where the source is asked its Torznab API.
const TORZNAB: &str = "/lemonfiber/indexer.source/v1/torznab";

/// Where the indexer search is handed a Torznab indexer.
const ADD_INDEXER: &str = "/lemonfiber/indexer.search/v1/add_indexer";

/// The Torznab API the source answers.
fn api() -> TorznabApi {
    TorznabApi {
        url: "http://trackarr:3000/api/torznab".to_owned(),
        api_key: "the-sources-key".to_owned(),
        categories: vec![2000, 5000],
    }
}

/// Both plugins first-party, the search declaring `minor` of `indexer.search@1`.
fn beside(project: &std::path::Path, minor: u32) -> crate::wiring::Fillers {
    let mut search = contracted(SEARCHING, SEARCH, "indexer.search");
    for placed in &mut search.services {
        placed.speaks = vec![format!("indexer.search@1.{minor}")];
    }
    let trusted: Vec<crate::plugin::first_party::FirstParty> = first_party(SOURCING)
        .into_iter()
        .chain(first_party(SEARCHING))
        .collect();
    fillers_trusting(
        Vec::new(),
        &[contracted(SOURCING, SOURCE, "indexer.source"), search],
        project,
        &trusted,
    )
}

/// What the pass came to over `http`, the search declaring `minor`, rehearsing where
/// `rehearsing`.
async fn registered(
    project: &std::path::Path,
    minor: u32,
    (http, rehearsing): (Arc<Fake>, bool),
) -> Vec<Wiring> {
    let mut ctx = contracted_ctx(project, SOURCE, true, http);
    let at = crate::plugin::key_file(project, SEARCH);
    let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
    let _ = std::fs::write(&at, crate::test_support::CONTRACTED_KEY);
    ctx.seams.engine = Arc::new(crate::test_support::contracted_engine(&[SOURCE, SEARCH]));
    ctx.dry_run = rehearsing;
    super::super::sourcing::seed_sources(&ctx, &beside(project, minor)).await
}

/// The source answering its name and API, and the search answering `added`.
fn answering(added: Answer) -> Arc<Fake> {
    Fake::by_path(vec![
        (
            IDENTITY,
            answered(&Identity {
                name: "Trackarr".to_owned(),
                version: "1.4.0".to_owned(),
            }),
        ),
        (TORZNAB, answered(&api())),
        (ADD_INDEXER, added),
    ])
}

/// Every Torznab indexer the search was handed.
fn handed(http: &Fake) -> Vec<TorznabIndexer> {
    asked_at(&http.requests(), ADD_INDEXER)
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("indexer")?.clone()).ok())
        .collect()
}

#[tokio::test]
async fn a_source_is_handed_to_the_indexer_search_named_as_it_names_itself() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-added");
    let http = answering(answered(&IndexerAdded::Added));

    let wirings = registered(&project, 3, (http.clone(), false)).await;

    assert!(
        matches!(wirings.as_slice(), [one] if one.state == State::Wired),
        "{wirings:?}"
    );
    let api = api();
    assert_eq!(
        handed(&http),
        [TorznabIndexer {
            dry_run: false,
            name: "Trackarr".to_owned(),
            url: api.url,
            api_key: api.api_key,
            categories: api.categories,
        }]
    );
}

#[tokio::test]
async fn a_source_the_search_already_holds_is_already_wired() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-unchanged");
    let http = answering(answered(&IndexerAdded::Unchanged));

    let wirings = registered(&project, 3, (http, false)).await;

    assert!(
        matches!(wirings.as_slice(), [one] if one.state == State::AlreadyWired),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_rehearsal_asks_the_search_to_change_nothing_and_says_what_it_would_add() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-rehearsed");
    let http = answering(answered(&IndexerAdded::Changed));

    let wirings = registered(&project, 3, (http.clone(), true)).await;

    assert!(
        matches!(
            wirings.as_slice(),
            [one] if matches!(&one.state, State::WouldWire { ours: Some(ours), .. }
                if ours == "http://trackarr:3000/api/torznab")
        ),
        "{wirings:?}"
    );
    assert!(
        handed(&http).iter().all(|one| one.dry_run),
        "{:?}",
        handed(&http)
    );
}

#[tokio::test]
async fn a_search_below_the_minor_that_adds_indexers_is_not_asked_and_the_pass_says_so() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-minor");
    let http = answering(answered(&IndexerAdded::Added));

    let wirings = registered(&project, 2, (http.clone(), false)).await;

    assert!(
        matches!(
            wirings.as_slice(),
            [one] if matches!(&one.state, State::Unmatched { reason }
                if reason.contains("does not declare indexer.search@1/add_indexer")
                    && reason.contains(SOURCE))
        ),
        "{wirings:?}"
    );
    assert!(handed(&http).is_empty());
}

#[tokio::test]
async fn a_search_answering_unsupported_leaves_the_source_unregistered_and_says_so() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-unsupported");
    let http = answering(refused(Kind::Unsupported));

    let wirings = registered(&project, 3, (http, false)).await;

    assert!(
        matches!(
            wirings.as_slice(),
            [one] if matches!(&one.state, State::Unmatched { reason }
                if reason.contains("cannot register"))
        ),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_source_that_does_not_answer_leaves_the_search_as_it_is() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-silent");
    let http = Fake::by_path(vec![
        (IDENTITY, refused(Kind::Unavailable)),
        (ADD_INDEXER, answered(&IndexerAdded::Added)),
    ]);

    let wirings = registered(&project, 3, (http.clone(), false)).await;

    assert!(
        matches!(wirings.as_slice(), [one]
            if !matches!(one.state, State::Wired | State::AlreadyWired)),
        "{wirings:?}"
    );
    assert!(handed(&http).is_empty());
}
