//! Registering each indexer source with the indexer search through `add_indexer`.

use super::*;
use crate::ports::service::{Identity, IndexerAdded, IndexerProtocol, TorznabApi, TorznabIndexer};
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
    beside_sources(project, minor, &[(SOURCING, SOURCE)])
}

/// Each source plugin of `sources`, by its id and its service's id, and the search, all
/// first-party, the search declaring `minor` of `indexer.search@1`.
fn beside_sources(
    project: &std::path::Path,
    minor: u32,
    sources: &[(&'static str, &str)],
) -> crate::wiring::Fillers {
    beside_holding(project, minor, sources, &[])
}

/// [`beside_sources`], each service of `waiting` held back as a pass holds back a service
/// waiting for what only the operator holds.
fn beside_holding(
    project: &std::path::Path,
    minor: u32,
    sources: &[(&'static str, &str)],
    waiting: &[&str],
) -> crate::wiring::Fillers {
    let mut search = contracted(SEARCHING, SEARCH, "indexer.search");
    for placed in &mut search.services {
        crate::test_support::adapted::restated(placed, vec![format!("indexer.search@1.{minor}")]);
    }
    let mut installed: Vec<crate::plugin::Installed> = sources
        .iter()
        .map(|(plugin, service)| contracted(plugin, service, "indexer.source"))
        .collect();
    installed.push(search);
    let trusted: Vec<crate::plugin::first_party::FirstParty> = sources
        .iter()
        .flat_map(|(plugin, _)| first_party(plugin))
        .chain(first_party(SEARCHING))
        .collect();
    let waiting: Vec<crate::model::Waiting> = waiting
        .iter()
        .map(|service| crate::model::Waiting {
            service: (*service).to_owned(),
            wants: Vec::new(),
        })
        .collect();
    let mut services = Vec::new();
    super::super::withholding::held_out(&mut services, &mut installed, &waiting);
    fillers_trusting(services, &installed, project, &trusted)
}

/// What the pass came to over `http`, the search declaring `minor`, rehearsing where
/// `rehearsing`.
async fn registered(
    project: &std::path::Path,
    minor: u32,
    (http, rehearsing): (Arc<Fake>, bool),
) -> Vec<Wiring> {
    registered_beside(project, &beside(project, minor), (http, rehearsing)).await
}

/// What the pass came to over `http` among `fillers`, rehearsing where `rehearsing`.
async fn registered_beside(
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
    (http, rehearsing): (Arc<Fake>, bool),
) -> Vec<Wiring> {
    reaching(project, fillers, (http, rehearsing), &[SOURCE, SEARCH]).await
}

/// What the pass came to over `http` among `fillers`, with only `running` running,
/// rehearsing where `rehearsing`.
async fn reaching(
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
    (http, rehearsing): (Arc<Fake>, bool),
    running: &[&str],
) -> Vec<Wiring> {
    let mut baseline = crate::baseline::Baseline::new();
    reaching_over(project, fillers, (http, rehearsing), running, &mut baseline).await
}

/// The same, recording into `baseline`.
async fn reaching_over(
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
    (http, rehearsing): (Arc<Fake>, bool),
    running: &[&str],
    baseline: &mut crate::baseline::Baseline,
) -> Vec<Wiring> {
    let mut ctx = contracted_ctx(project, SOURCE, true, http);
    let at = crate::plugin::key_file(project, SEARCH);
    let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
    let _ = std::fs::write(&at, crate::test_support::CONTRACTED_KEY);
    ctx.seams.engine = Arc::new(crate::test_support::contracted_engine(running));
    ctx.dry_run = rehearsing;
    super::super::sourcing::seed_sources(&ctx, fillers, baseline).await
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

/// What the core names the source's indexer: after the bringing plugin's id and the
/// service's id.
const NAMED_BY_THE_CORE: &str = "lemonfiber: sourcing/trackarr";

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
            name: NAMED_BY_THE_CORE.to_owned(),
            url: api.url,
            api_key: api.api_key,
            categories: api.categories,
            tag: SOURCE_TAG.to_owned(),
            rekey: false,
            protocol: IndexerProtocol::Torrent,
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
                if reason.contains("does not offer indexer.search@1/add_indexer")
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

#[tokio::test]
async fn a_source_held_back_is_asked_nothing_and_named_nowhere_until_it_is_given_what_it_waits_for()
{
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-held-back");
    let http = answering(answered(&IndexerAdded::Added));
    let held = beside_holding(&project, 3, &[(SOURCING, SOURCE)], &[SOURCE]);

    let waiting = registered_beside(&project, &held, (http.clone(), false)).await;

    assert!(waiting.is_empty(), "{waiting:?}");
    assert!(http.requests().is_empty(), "{:?}", http.requests());

    let given = registered(&project, 3, (http.clone(), false)).await;

    assert!(
        matches!(given.as_slice(), [one] if one.state == State::Wired),
        "{given:?}"
    );
    assert_eq!(handed(&http).len(), 1);

    let taken = registered_beside(&project, &held, (http.clone(), false)).await;

    assert!(taken.is_empty(), "{taken:?}");
    assert_eq!(handed(&http).len(), 1);
}

#[tokio::test]
async fn a_source_with_no_indexer_search_beside_it_is_passed_over() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-unsearched");
    let http = answering(answered(&IndexerAdded::Added));
    let fillers = fillers_trusting(
        Vec::new(),
        &[contracted(SOURCING, SOURCE, "indexer.source")],
        &project,
        &first_party(SOURCING),
    );

    let wirings = reaching(&project, &fillers, (http.clone(), false), &[SOURCE]).await;

    assert!(wirings.is_empty(), "{wirings:?}");
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

#[tokio::test]
async fn two_sources_resolving_to_one_name_are_neither_registered_and_the_pass_names_both() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-alike");
    let http = answering(answered(&IndexerAdded::Added));
    let fillers = beside_sources(&project, 3, &[(SOURCING, SOURCE), ("SOURCING", "TRACKARR")]);

    let wirings = registered_beside(&project, &fillers, (http.clone(), false)).await;

    assert_eq!(wirings.len(), 2, "{wirings:?}");
    assert!(
        wirings
            .iter()
            .all(|one| matches!(&one.state, State::Unmatched { reason }
            if reason.contains(SOURCE) && reason.contains("TRACKARR")
                && reason.contains("neither"))),
        "{wirings:?}"
    );
    assert!(handed(&http).is_empty(), "{:?}", handed(&http));
}

#[tokio::test]
async fn a_source_or_a_search_that_cannot_be_asked_registers_nothing_and_the_pass_says_which() {
    for (running, unasked) in [
        (SEARCH, "cannot be asked over indexer.source"),
        (SOURCE, "cannot be asked over indexer.search"),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-unasked");
        let http = answering(answered(&IndexerAdded::Added));

        let wirings = reaching(
            &project,
            &beside(&project, 3),
            (http.clone(), false),
            &[running],
        )
        .await;

        assert!(
            matches!(wirings.as_slice(), [one] if matches!(&one.state,
                State::Skipped { reason } if reason.contains(unasked))),
            "{wirings:?}"
        );
        assert!(handed(&http).is_empty());
    }
}

#[tokio::test]
async fn a_search_refusing_the_indexer_leaves_the_source_unregistered_with_its_words() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-refused");
    let http = answering(refused(Kind::Refused));

    let wirings = registered(&project, 3, (http.clone(), false)).await;

    assert!(
        matches!(wirings.as_slice(), [one] if matches!(one.state, State::Failed { .. })),
        "{wirings:?}"
    );
}

#[test]
fn a_source_the_stack_ships_is_named_after_its_service_alone() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-shipped");
    let fillers = beside(&project, 3);
    let shipped = fillers.service(SOURCE).cloned().map(|mut one| {
        one.origin = crate::origin::Origin::Bundled;
        super::super::sourcing::registered_as(&one)
    });

    assert_eq!(shipped.as_deref(), Some("lemonfiber: trackarr"));
}

#[test]
fn a_source_declaring_no_port_is_not_registered_and_the_pass_says_so() {
    let unplaced = super::super::sourcing::at_its_own_address(SOURCE, None, &api());

    assert_eq!(
        unplaced,
        Err(
            "trackarr declares no port it listens on, so its Torznab API is not registered"
                .to_owned()
        )
    );
}

#[path = "sourcing/rekeying.rs"]
mod rekeying;

#[path = "sourcing/operators.rs"]
mod operators;

#[path = "sourcing/removing.rs"]
mod removing;

#[tokio::test]
async fn a_search_that_states_nothing_is_handed_no_source_and_asked_nothing_out() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("sourcing-unstated");
    let http = answering(answered(&IndexerAdded::Added));
    let mut fillers = beside(&project, 5);
    fillers.silenced(SEARCH);
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(
        SEARCH,
        "source key: lemonfiber: removed/trackarr",
        "a-fingerprint",
        crate::instant::Instant::from_seconds(1_793_404_800),
    );

    let running = [SOURCE, SEARCH];
    let wirings = reaching_over(
        &project,
        &fillers,
        (http.clone(), false),
        &running,
        &mut baseline,
    )
    .await;

    let command = format!("lemonfiber plugin update {SEARCHING}");
    let said = wirings
        .iter()
        .filter(|one| match &one.state {
            State::Unmatched { reason } | State::Skipped { reason } => reason.contains(&command),
            _ => false,
        })
        .count();
    assert_eq!(said, 2, "{wirings:?}");
    assert!(handed(&http).is_empty());
    assert!(!http.asked_for("remove_indexer"));
}
