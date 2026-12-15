//! Registering each indexer source with the indexer search through `add_indexer`.

use super::*;
use crate::ports::service::{Identity, IndexerAdded, TorznabApi, TorznabIndexer};
use crate::test_support::adapted::{answered, asked_at, refused};
use crate::test_support::CONTRACTED_PORT;
use lemonfiber_contract::capabilities::indexer::SOURCE_TAG;
use lemonfiber_contract::wire::Kind;

/// The plugin bringing the indexer source.
const SOURCING: &str = "sourcing";

/// Its service, speaking `indexer.source`.
const SOURCE: &str = "trackarr";

/// The plugin bringing the indexer search.
const SEARCHING: &str = "searching";

/// Its service, speaking `indexer.search`.
const SEARCH: &str = "indexer";

/// Where the source would be asked its name, which names nothing the core registers.
const IDENTITY: &str = "/lemonfiber/indexer.source/v1/identity";

/// Where the source is asked its Torznab API.
const TORZNAB: &str = "/lemonfiber/indexer.source/v1/torznab";

/// Where the indexer search is handed a Torznab indexer.
const ADD_INDEXER: &str = "/lemonfiber/indexer.search/v1/add_indexer";

/// The Torznab API the source answers, at its own address on the stack's network.
fn api() -> TorznabApi {
    served_at(&format!("http://{SOURCE}:{CONTRACTED_PORT}/api/torznab"))
}

/// The Torznab API the source answers at `url`.
fn served_at(url: &str) -> TorznabApi {
    TorznabApi {
        url: url.to_owned(),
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

/// The source answering a name of an indexer the search may hold and its API, and the
/// search answering `added`.
fn answering(added: Answer) -> Arc<Fake> {
    answering_at(&api(), added)
}

/// The source answering `api`, and the search answering `added`.
fn answering_at(api: &TorznabApi, added: Answer) -> Arc<Fake> {
    Fake::by_path(vec![
        (
            IDENTITY,
            answered(&Identity {
                name: "An indexer the search already holds".to_owned(),
                version: "1.4.0".to_owned(),
            }),
        ),
        (TORZNAB, answered(api)),
        (ADD_INDEXER, added),
    ])
}

/// What the core names the source's indexer: after the name the operator knows the
/// source's service by.
fn named_by_the_core(project: &std::path::Path) -> String {
    let fillers = beside(project, 3);
    let serving = fillers.service(SOURCE).map(|one| one.name.clone());
    format!("lemonfiber: {}", serving.unwrap_or_default())
}

/// Every Torznab indexer the search was handed.
fn handed(http: &Fake) -> Vec<TorznabIndexer> {
    asked_at(&http.requests(), ADD_INDEXER)
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("indexer")?.clone()).ok())
        .collect()
}

#[tokio::test]
async fn a_source_is_handed_to_the_indexer_search_under_the_name_and_tag_the_core_owns() {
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
            name: named_by_the_core(&project),
            url: api.url,
            api_key: api.api_key,
            categories: api.categories,
            tag: SOURCE_TAG.to_owned(),
        }]
    );
    assert!(
        !http
            .requests()
            .iter()
            .any(|one| one.url.ends_with(IDENTITY)),
        "the name the source answers names nothing the core registers"
    );
}

#[tokio::test]
async fn an_indexer_the_core_did_not_add_is_left_as_it_is_and_the_pass_says_so() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-untagged");
    let http = answering(answered(&IndexerAdded::Untagged));

    let wirings = registered(&project, 3, (http, false)).await;

    assert!(
        matches!(
            wirings.as_slice(),
            [one] if matches!(&one.state, State::Unmatched { reason }
                if reason.contains("did not add") && reason.contains(SEARCH))
        ),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_source_answering_another_services_address_is_not_handed_on_and_the_pass_says_so() {
    for (elsewhere, at) in [
        ("http://indexer:9696/api/v1/indexer", "indexer:9696"),
        ("http://trackarr:9/api/torznab", "trackarr:9"),
        ("http://169.254.169.254/latest", "169.254.169.254:80"),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-elsewhere");
        let http = answering_at(&served_at(elsewhere), answered(&IndexerAdded::Added));

        let wirings = registered(&project, 3, (http.clone(), false)).await;

        assert!(
            matches!(
                wirings.as_slice(),
                [one] if matches!(&one.state, State::Unmatched { reason }
                    if reason.contains(at) && reason.contains(SOURCE)
                        && !reason.contains("the-sources-key"))
            ),
            "{elsewhere}: {wirings:?}"
        );
        assert!(handed(&http).is_empty(), "{elsewhere}");
    }
}

#[tokio::test]
async fn a_source_answering_no_address_it_can_be_reached_at_is_not_handed_on() {
    for unreachable in [
        "not an address",
        "file:///etc/passwd",
        "http://someone:secret@trackarr/api",
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-unreachable");
        let http = answering_at(&served_at(unreachable), answered(&IndexerAdded::Added));

        let wirings = registered(&project, 3, (http.clone(), false)).await;

        assert!(
            matches!(
                wirings.as_slice(),
                [one] if matches!(&one.state, State::Unmatched { reason }
                    if reason.contains("no host and port"))
            ),
            "{unreachable}: {wirings:?}"
        );
        assert!(handed(&http).is_empty(), "{unreachable}");
    }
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
                if *ours == api().url)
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
        (TORZNAB, refused(Kind::Unavailable)),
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
