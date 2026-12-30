//! Handing a cross-seed tool its torrent client and its indexers' feeds, and an announce
//! watcher every destination it delivers to.

use super::*;
use crate::ports::service::{AnnounceDestinations, CrossSeedClient, Handed};
use crate::test_support::adapted::{answered, asked_at, refused};
use lemonfiber_contract::capabilities::indexer::search;
use lemonfiber_contract::wire::Kind;

/// Where a cross-seed tool is handed its torrent client.
const USE_CLIENT: &str = "/lemonfiber/torrent.crossseed/v1/use_client";

/// Where a cross-seed tool is handed its indexers' feeds.
const USE_INDEXERS: &str = "/lemonfiber/torrent.crossseed/v1/use_indexers";

/// The plugin bringing the cross-seed tool.
const SEEDING: &str = "seeding";

/// The plugin bringing the announce watcher.
const ANNOUNCING: &str = "announcing";

/// Where an announce watcher is handed every destination.
const USE_DESTINATIONS: &str = "/lemonfiber/release.announce/v1/use_destinations";

/// An ask of `capability`, of every filler where `each`.
fn asking(capability: &str, each: bool) -> crate::plugin::Asking {
    crate::plugin::Asking {
        native: None,
        capability: capability.to_owned(),
        each,
        files: None,
        media_types: Vec::new(),
    }
}

/// A plugin `plugin` whose service `service` speaks `capability` and makes `asks`.
fn automation(
    plugin: &str,
    service: &str,
    capability: &str,
    asks: &[crate::plugin::Asking],
) -> crate::plugin::Installed {
    let mut installed = contracted(plugin, service, capability);
    for placed in &mut installed.services {
        placed.asks = asks.to_vec();
    }
    installed
}

/// The cross-seed tool of [`SEEDING`], asking for the torrent client and every indexer, with
/// `rehearsal` as its rehearsal sibling where it names one.
fn cross_seed(rehearsal: Option<&str>) -> crate::plugin::Installed {
    let mut installed = automation(
        SEEDING,
        "cross-seed",
        "torrent.crossseed",
        &[
            asking("download.torrent", false),
            asking("indexer.search", true),
        ],
    );
    for placed in &mut installed.services {
        placed.fields.rehearsal =
            rehearsal.map(|service| lemonfiber_manifest::container::Rehearsal {
                service: service.to_owned(),
                at: "/rehearsal".to_owned(),
            });
    }
    installed
}

/// The announce watcher of [`ANNOUNCING`], asking for the torrent client and every curator.
fn announce() -> crate::plugin::Installed {
    automation(
        ANNOUNCING,
        "autobrr",
        "release.announce",
        &[
            asking("download.torrent", false),
            asking("library.curate", true),
        ],
    )
}

/// `tool`, written at `project` and its `plugin` trusted as first-party, beside the torrent client moved
/// into its plugin, every curator moved into its own, and `indexer` where there is one.
fn beside(
    project: &std::path::Path,
    (plugin, tool): (&'static str, crate::plugin::Installed),
    indexer: Option<crate::plugin::Installed>,
) -> crate::wiring::Fillers {
    let curators = vec![
        curator("sonarr", 8989, "tv"),
        curator("radarr", 7878, "movies"),
    ];
    let installed: Vec<crate::plugin::Installed> = [tool]
        .into_iter()
        .chain(crate::test_support::torrent::moved())
        .chain(indexer)
        .chain(curators_moved(&curators))
        .collect();
    fillers_trusting(
        curators,
        &installed,
        project,
        &beside_the_bundle(&first_party(plugin)),
    )
}

/// What the pass hands over `http`, asking `service` at `project`, rehearsing where
/// `rehearsing`.
async fn handed(
    project: &std::path::Path,
    service: &str,
    fillers: &crate::wiring::Fillers,
    (http, rehearsing): (Arc<Fake>, bool),
) -> Vec<Wiring> {
    let mut ctx = contracted_ctx(project, service, true, http);
    ctx.dry_run = rehearsing;
    super::super::automating::seed_automations(&ctx, fillers).await
}

/// What each call to `at` over `http` was given, read as `T`.
fn sent<T: serde::de::DeserializeOwned>(http: &Fake, at: &str) -> Vec<T> {
    asked_at(&http.requests(), at)
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("given")?.clone()).ok())
        .collect()
}

/// Each wiring as its connection and its state.
fn states(wirings: &[Wiring]) -> Vec<(&str, &State)> {
    wirings
        .iter()
        .map(|wiring| (wiring.connection.as_str(), &wiring.state))
        .collect()
}

#[tokio::test]
async fn the_cross_seed_tool_is_handed_its_torrent_client_where_it_answers() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-client");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::Changed))]);

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, cross_seed(None)), None),
        (http.clone(), false),
    )
    .await;

    assert_eq!(
        states(&wirings),
        [(
            "cross-seed the stand-in adding to qBittorrent",
            &State::Wired
        )],
        "{wirings:?}"
    );
    let given: Vec<CrossSeedClient> = sent(&http, USE_CLIENT);
    assert!(
        matches!(
            given.as_slice(),
            [one] if !one.dry_run && one.host == "qbittorrent" && one.protocol.0 == "qbittorrent"
        ),
        "{given:?}"
    );
}

#[tokio::test]
async fn a_client_already_held_is_said_to_be_already_wired() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-held");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::Unchanged))]);

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, cross_seed(None)), None),
        (http, false),
    )
    .await;

    assert_eq!(
        states(&wirings),
        [(
            "cross-seed the stand-in adding to qBittorrent",
            &State::AlreadyWired
        )]
    );
}

#[tokio::test]
async fn a_rehearsal_asks_the_tool_to_rehearse_and_says_what_it_would_hand() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-rehearsed");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::Changed))]);

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, cross_seed(None)), None),
        (http.clone(), true),
    )
    .await;

    assert!(
        matches!(
            wirings.as_slice(),
            [one] if matches!(&one.state, State::WouldWire { ours: Some(ours), .. }
                if ours == "qbittorrent:8081")
        ),
        "{wirings:?}"
    );
    let given: Vec<CrossSeedClient> = sent(&http, USE_CLIENT);
    assert!(
        matches!(given.as_slice(), [one] if one.dry_run),
        "{given:?}"
    );
}

#[tokio::test]
async fn a_tool_taking_it_up_on_restart_says_its_rehearsal_sibling_restarts_with_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-on-restart");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::OnRestart))]);

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(
            &project,
            (SEEDING, cross_seed(Some("cross-seed-rehearsal"))),
            None,
        ),
        (http, true),
    )
    .await;

    assert!(
        matches!(
            wirings.as_slice(),
            [one] if matches!(&one.state, State::WouldWire { ours: Some(ours), .. }
                if ours.ends_with(
                    "cross-seed and cross-seed-rehearsal may restart to take it up"
                ))
        ),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_tool_that_refuses_is_not_reported_as_wired() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-refused");
    let http = Fake::by_path(vec![(USE_CLIENT, refused(Kind::Refused))]);

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, cross_seed(None)), None),
        (http, false),
    )
    .await;

    assert!(
        !wirings.is_empty()
            && wirings
                .iter()
                .all(|wiring| !matches!(wiring.state, State::Wired | State::AlreadyWired)),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn an_indexer_whose_plugin_states_nothing_hands_no_indexer_and_names_the_update() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-unstated");
    let http = Fake::by_path(vec![
        (USE_CLIENT, answered(&Handed::Unchanged)),
        (USE_INDEXERS, answered(&Handed::Changed)),
    ]);
    let mut fillers = beside(&project, (SEEDING, cross_seed(None)), feeding());
    fillers.silenced(INDEXER.adapter);

    let wirings = handed(&project, "cross-seed", &fillers, (http.clone(), false)).await;

    let command = format!("lemonfiber plugin update {}", INDEXER.plugin);
    assert!(
        wirings.iter().any(|wiring| matches!(&wiring.state,
            State::Skipped { reason } if reason.contains(&command))),
        "{wirings:?}"
    );
    assert!(sent::<serde_json::Value>(&http, USE_INDEXERS).is_empty());
}

#[tokio::test]
async fn an_indexer_below_the_minor_that_answers_feeds_hands_no_indexer_and_says_why() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-feeds");
    let http = Fake::by_path(vec![
        (USE_CLIENT, answered(&Handed::Unchanged)),
        (USE_INDEXERS, answered(&Handed::Changed)),
    ]);

    let below = INDEXER.installed().map(|mut installed| {
        for placed in &mut installed.services {
            if placed.service == INDEXER.adapter {
                crate::test_support::adapted::restated(
                    placed,
                    vec![lemonfiber_contract::spoken(
                        search::CAPABILITY,
                        search::MAJOR,
                    )],
                );
            }
        }
        installed
    });

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, cross_seed(None)), below),
        (http.clone(), false),
    )
    .await;

    assert!(
        wirings.iter().any(|wiring| matches!(&wiring.state,
            State::Skipped { reason }
                if reason.contains("does not offer indexer.search@1/feeds"))),
        "{wirings:?}"
    );
    assert!(sent::<serde_json::Value>(&http, USE_INDEXERS).is_empty());
}

#[tokio::test]
async fn the_announce_watcher_is_handed_every_client_and_curator_at_once() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-destinations");
    let http = Fake::by_path(vec![(USE_DESTINATIONS, answered(&Handed::Changed))]);

    let wirings = handed(
        &project,
        "autobrr",
        &beside(&project, (ANNOUNCING, announce()), None),
        (http.clone(), false),
    )
    .await;

    assert_eq!(
        states(&wirings),
        [(
            "autobrr the stand-in delivering to every destination",
            &State::Wired
        )],
        "{wirings:?}"
    );
    let given: Vec<AnnounceDestinations> = sent(&http, USE_DESTINATIONS);
    let mut reached: Vec<(String, String, Option<String>, bool)> = given
        .iter()
        .flat_map(|one| &one.destinations)
        .map(|target| {
            (
                target.name.clone(),
                target.protocol.0.clone(),
                target.media_type.clone(),
                target.credential == Credential::ApiKey(MINTED.to_owned()),
            )
        })
        .collect();
    reached.sort();
    assert_eq!(
        reached,
        [
            (
                "Radarr".to_owned(),
                "servarr".to_owned(),
                Some("movies".to_owned()),
                true
            ),
            (
                "Sonarr".to_owned(),
                "servarr".to_owned(),
                Some("tv".to_owned()),
                true
            ),
            (
                "qBittorrent".to_owned(),
                "qbittorrent".to_owned(),
                None,
                false
            ),
        ]
    );
}

#[tokio::test]
async fn a_curator_holding_no_minted_key_holds_every_destination_back() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-unkeyed");
    let http = Fake::by_path(vec![(USE_DESTINATIONS, answered(&Handed::Changed))]);
    let ctx = forgetting_minted(contracted_ctx(&project, "autobrr", true, http.clone()));

    let wirings = super::super::automating::seed_automations(
        &ctx,
        &beside(&project, (ANNOUNCING, announce()), None),
    )
    .await;

    assert!(
        matches!(wirings.as_slice(), [one] if matches!(one.state, State::Skipped { .. })),
        "{wirings:?}"
    );
    assert!(sent::<serde_json::Value>(&http, USE_DESTINATIONS).is_empty());
}

#[tokio::test]
async fn a_tool_speaking_neither_contract_is_handed_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-unspoken");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::Changed))]);
    let mut silent = cross_seed(None);
    for placed in &mut silent.services {
        placed.speaks.clear();
    }

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, silent), None),
        (http.clone(), false),
    )
    .await;

    assert!(wirings.is_empty(), "{wirings:?}");
    assert!(http.requests().is_empty());
}

/// The indexer moved into its plugin, its adapter declaring `indexer.search` at the minor
/// that answers `feeds`.
fn feeding() -> Option<crate::plugin::Installed> {
    INDEXER.installed().map(|mut installed| {
        for placed in &mut installed.services {
            if placed.service == INDEXER.adapter {
                crate::test_support::adapted::restated(
                    placed,
                    vec!["indexer.search@1.2".to_owned()],
                );
            }
        }
        installed
    })
}

/// What the pass hands the cross-seed tool over `http` beside [`feeding`], the indexer's
/// adapter running and keyed where `reached`.
async fn fed(project: &std::path::Path, http: Arc<Fake>, reached: bool) -> Vec<Wiring> {
    let mut ctx = contracted_ctx(project, "cross-seed", true, http);
    if reached {
        ctx.seams.engine = Arc::new(INDEXER.running().over(Arc::clone(&ctx.seams.engine)));
        ctx.seams.confined = crate::test_support::adapted::holding_keys(
            Arc::clone(&ctx.seams.confined),
            &[INDEXER.adapter],
        );
    }
    super::super::automating::seed_automations(
        &ctx,
        &beside(project, (SEEDING, cross_seed(None)), feeding()),
    )
    .await
}

/// The state the pass came to searching every indexer.
fn searching(wirings: &[Wiring]) -> Option<&State> {
    wirings
        .iter()
        .find(|wiring| wiring.connection == "cross-seed the stand-in searching every indexer")
        .map(|wiring| &wiring.state)
}

#[tokio::test]
async fn every_feed_the_indexer_answers_is_handed_to_the_cross_seed_tool_at_once() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-fed");
    let feed = crate::ports::service::TorznabFeed {
        name: "a source".to_owned(),
        url: "http://prowlarr:9696/1/api".to_owned(),
        api_key: "the-indexers-key".to_owned(),
    };
    let http = Fake::by_path(vec![
        (USE_CLIENT, answered(&Handed::Unchanged)),
        (
            crate::test_support::indexer::searching("feeds"),
            answered(&[&feed]),
        ),
        (USE_INDEXERS, answered(&Handed::Changed)),
    ]);

    let wirings = fed(&project, http.clone(), true).await;

    assert_eq!(searching(&wirings), Some(&State::Wired), "{wirings:?}");
    let given: Vec<crate::ports::service::CrossSeedIndexers> = sent(&http, USE_INDEXERS);
    assert_eq!(
        given,
        [crate::ports::service::CrossSeedIndexers {
            dry_run: false,
            indexers: vec![feed],
        }]
    );
}

#[tokio::test]
async fn an_indexer_refusing_its_feeds_hands_the_tool_none() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-unfed");
    let http = Fake::by_path(vec![
        (USE_CLIENT, answered(&Handed::Unchanged)),
        (
            crate::test_support::indexer::searching("feeds"),
            refused(Kind::Refused),
        ),
        (USE_INDEXERS, answered(&Handed::Changed)),
    ]);

    let wirings = fed(&project, http.clone(), true).await;

    let state = searching(&wirings);
    assert!(state.is_some(), "{wirings:?}");
    assert!(!matches!(state, Some(State::Wired | State::AlreadyWired)));
    assert!(sent::<serde_json::Value>(&http, USE_INDEXERS).is_empty());
}

#[tokio::test]
async fn an_indexer_that_cannot_be_asked_hands_the_tool_none_and_says_why() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-unasked");
    let http = Fake::by_path(vec![
        (USE_CLIENT, answered(&Handed::Unchanged)),
        (USE_INDEXERS, answered(&Handed::Changed)),
    ]);

    let wirings = fed(&project, http.clone(), false).await;

    assert!(
        matches!(searching(&wirings), Some(State::Skipped { reason })
            if reason.contains("cannot be asked over indexer.search")),
        "{wirings:?}"
    );
    assert!(sent::<serde_json::Value>(&http, USE_INDEXERS).is_empty());
}

#[tokio::test]
async fn a_tool_taking_it_up_on_restart_that_cannot_be_restarted_says_it_failed() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-unrestarted");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::OnRestart))]);

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, cross_seed(None)), None),
        (http, false),
    )
    .await;

    assert!(
        matches!(wirings.as_slice(), [one] if matches!(&one.state, State::Failed { detail }
            if detail.contains("only once it starts again"))),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_client_holding_no_credential_is_not_handed_to_the_cross_seed_tool() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-uncredentialed");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::Changed))]);
    let ctx = forgetting_minted(contracted_ctx(&project, "cross-seed", true, http.clone()));

    let wirings = super::super::automating::seed_automations(
        &ctx,
        &beside(&project, (SEEDING, cross_seed(None)), None),
    )
    .await;

    assert!(
        matches!(wirings.as_slice(), [one] if matches!(one.state, State::Skipped { .. })),
        "{wirings:?}"
    );
    assert!(sent::<serde_json::Value>(&http, USE_CLIENT).is_empty());
}

#[tokio::test]
async fn a_watcher_reaching_curators_only_over_another_contract_is_handed_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-otherwise");
    let http = Fake::by_path(vec![(USE_DESTINATIONS, answered(&Handed::Changed))]);
    let mut watcher = automation(
        ANNOUNCING,
        "autobrr",
        "release.announce",
        &[asking("library.curate", true)],
    );
    for placed in &mut watcher.services {
        placed.speaks.push("subtitles.fetch@1".to_owned());
        placed.provides.push("subtitles.fetch".to_owned());
    }

    let wirings = handed(
        &project,
        "autobrr",
        &beside(&project, (ANNOUNCING, watcher), None),
        (http.clone(), false),
    )
    .await;

    assert!(wirings.is_empty(), "{wirings:?}");
    assert!(sent::<serde_json::Value>(&http, USE_DESTINATIONS).is_empty());
}

#[tokio::test]
async fn a_tool_reaching_no_torrent_client_is_handed_none() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-clientless");
    let http = Fake::by_path(vec![(USE_CLIENT, answered(&Handed::Changed))]);
    let tool = automation(
        SEEDING,
        "cross-seed",
        "torrent.crossseed",
        &[asking("indexer.search", true)],
    );

    let wirings = handed(
        &project,
        "cross-seed",
        &beside(&project, (SEEDING, tool), feeding()),
        (http.clone(), false),
    )
    .await;

    assert!(
        wirings
            .iter()
            .all(|one| !one.connection.contains("adding to")),
        "{wirings:?}"
    );
    assert!(sent::<serde_json::Value>(&http, USE_CLIENT).is_empty());
}

#[tokio::test]
async fn a_curator_holding_no_minted_key_holds_a_watcher_reaching_only_curators_back() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("automating-curators-unkeyed");
    let http = Fake::by_path(vec![(USE_DESTINATIONS, answered(&Handed::Changed))]);
    let ctx = forgetting_minted(contracted_ctx(&project, "autobrr", true, http.clone()));
    let watcher = automation(
        ANNOUNCING,
        "autobrr",
        "release.announce",
        &[asking("library.curate", true)],
    );

    let wirings = super::super::automating::seed_automations(
        &ctx,
        &beside(&project, (ANNOUNCING, watcher), None),
    )
    .await;

    assert!(
        matches!(wirings.as_slice(), [one] if matches!(one.state, State::Skipped { .. })),
        "{wirings:?}"
    );
    assert!(sent::<serde_json::Value>(&http, USE_DESTINATIONS).is_empty());
}
