//! The operator's own indexer, handed to the indexer search as its host under the core's
//! tag, as the protocol it serves, with the categories its own `t=caps` answers.

use super::*;
use crate::baseline::Baseline;
use crate::ports::service::{IndexerRemoval, IndexerRemoved};

/// Where the operator's indexer answers.
const URL: &str = "https://indexer.example/api";

/// The key the operator's indexer takes.
const KEY: &str = "the-operators-own-key";

/// What the core names the operator's indexer.
const YOURS: &str = "lemonfiber: indexer.example";

/// Where the indexer search is asked to take an indexer back out.
const REMOVE_INDEXER: &str = "/lemonfiber/indexer.search/v1/remove_indexer";

/// What the operator's indexer answers when asked the categories it serves.
const CAPS: &str = r#"<caps><categories><category id="2000" name="Movies"><subcat id="2040" name="HD"/></category><category id="5000" name="TV"/></categories></caps>"#;

/// The settings of a stack downloading over `protocols`, holding the operator's indexer,
/// and `more` beside them.
fn settings(protocols: &str, more: &str) -> String {
    format!("{protocols}\nINDEXER_URL={URL}\nINDEXER_APIKEY={KEY}\n{more}")
}

/// A stack downloading over torrents alone.
const TORRENTS: &str = "LEMONFIBER_TORRENT=on";

/// A stack downloading over Usenet alone.
const USENET: &str = "LEMONFIBER_USENET=on";

/// A stack downloading over both.
const BOTH: &str = "LEMONFIBER_TORRENT=on\nLEMONFIBER_USENET=on";

/// The source and its search answering, the operator's indexer answering `caps`, and
/// the search answering `added` to every indexer and `removed` to every removal.
fn indexing(caps: Answer, added: Answer) -> Arc<Fake> {
    Fake::by_path(vec![
        ("t=caps", caps),
        (
            IDENTITY,
            answered(&Identity {
                name: "An indexer the search already holds".to_owned(),
                version: "1.4.0".to_owned(),
            }),
        ),
        (TORZNAB, answered(&api())),
        (ADD_INDEXER, added),
        (REMOVE_INDEXER, answered(&IndexerRemoved::Removed)),
    ])
}

/// `env` written as the stack's settings in `project`: the indexer's key kept in the
/// secret store, as a `config set` keeps it, and the rest in the environment file.
fn holding(project: &std::path::Path, env: &str) {
    let file = project.join(".env");
    let (keys, rest): (Vec<&str>, Vec<&str>) = env
        .lines()
        .partition(|line| line.starts_with("INDEXER_APIKEY="));
    let _ = std::fs::write(&file, rest.join("\n"));
    for line in keys {
        let value = line.trim_start_matches("INDEXER_APIKEY=");
        crate::test_support::held_secret(&file, "INDEXER_APIKEY", value);
    }
}

/// What the pass came to among `fillers` over `http` with the settings `env`, recording
/// into `baseline`, with `ctx` as `adjusted` leaves it.
async fn handing(
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
    (http, env): (Arc<Fake>, &str),
    baseline: &mut Baseline,
    adjusted: impl FnOnce(&mut Ctx),
) -> Vec<Wiring> {
    let mut ctx = contracted_ctx(project, SOURCE, true, http);
    holding(project, env);
    let at = crate::plugin::key_file(project, SEARCH);
    let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
    let _ = std::fs::write(&at, crate::test_support::CONTRACTED_KEY);
    ctx.seams.engine = Arc::new(crate::test_support::contracted_engine(&[SOURCE, SEARCH]));
    adjusted(&mut ctx);
    super::super::super::sourcing::seed_sources(&ctx, fillers, baseline).await
}

/// The pass over `http` with the settings `env`, the search first-party and declaring
/// `minor`.
async fn handed_over(
    project: &std::path::Path,
    minor: u32,
    (http, env): (Arc<Fake>, &str),
) -> Vec<Wiring> {
    let fillers = beside(project, minor);
    handing(project, &fillers, (http, env), &mut Baseline::new(), |_| {}).await
}

/// The wiring of the operator's indexer.
fn yours(wirings: &[Wiring]) -> Option<&Wiring> {
    wirings
        .iter()
        .find(|one| one.connection.starts_with("your indexer"))
}

/// Every indexer the search was handed under the operator's indexer's name.
fn handed_yours(http: &Fake) -> Vec<TorznabIndexer> {
    handed(http)
        .into_iter()
        .filter(|one| one.name == YOURS)
        .collect()
}

/// Whether any wiring or request but the two the key is meant for carries the key.
fn leaks(wirings: &[Wiring], http: &Fake) -> bool {
    format!("{wirings:?}").contains(KEY)
        || http
            .requests()
            .iter()
            .filter(|one| !one.url.contains("t=caps") && !one.url.ends_with(ADD_INDEXER))
            .any(|one| format!("{one:?}").contains(KEY))
}

#[tokio::test]
async fn the_operators_indexer_is_handed_as_its_host_under_the_tag_with_what_it_serves() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-handed");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let wirings = handed_over(&project, 5, (http.clone(), &settings(TORRENTS, ""))).await;

    assert_eq!(
        yours(&wirings).map(|one| &one.state),
        Some(&State::Wired),
        "{wirings:?}"
    );
    assert_eq!(
        handed_yours(&http),
        [TorznabIndexer {
            dry_run: false,
            name: YOURS.to_owned(),
            url: URL.to_owned(),
            api_key: KEY.to_owned(),
            categories: vec![2000, 2040, 5000],
            tag: SOURCE_TAG.to_owned(),
            rekey: true,
            protocol: IndexerProtocol::Torrent,
        }]
    );
    let caps = http
        .requests()
        .into_iter()
        .find(|one| one.url.contains("t=caps"))
        .map(|one| one.url);
    assert_eq!(
        caps.as_deref(),
        Some("https://indexer.example/api?t=caps&apikey=the-operators-own-key")
    );
    assert!(!leaks(&wirings, &http));
}

#[tokio::test]
async fn the_protocol_follows_the_stack_and_is_read_where_it_downloads_over_both() {
    for (env, protocol) in [
        (settings(USENET, ""), IndexerProtocol::Usenet),
        (
            settings(BOTH, "INDEXER_PROTOCOL=usenet"),
            IndexerProtocol::Usenet,
        ),
        (
            settings(BOTH, "INDEXER_PROTOCOL=Torrent"),
            IndexerProtocol::Torrent,
        ),
        (
            settings(TORRENTS, "INDEXER_PROTOCOL=usenet"),
            IndexerProtocol::Torrent,
        ),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("operators-protocol");
        let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

        handed_over(&project, 5, (http.clone(), &env)).await;

        let protocols: Vec<IndexerProtocol> =
            handed_yours(&http).iter().map(|one| one.protocol).collect();
        assert_eq!(protocols, [protocol], "{env}");
    }
}

#[tokio::test]
async fn a_stack_downloading_over_both_with_no_protocol_named_hands_nothing_and_says_what_to_set() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-unnamed");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let wirings = handed_over(&project, 5, (http.clone(), &settings(BOTH, ""))).await;

    assert!(
        matches!(yours(&wirings), Some(Wiring { state: State::Skipped { reason }, severity: Severity::Warning { remediation, .. }, .. })
            if reason.contains("INDEXER_PROTOCOL")
                && remediation.contains("lemonfiber config set INDEXER_PROTOCOL")),
        "{wirings:?}"
    );
    assert!(!http.asked_for("t=caps"));
    assert!(handed_yours(&http).is_empty());
}

#[tokio::test]
async fn a_usenet_indexer_is_not_handed_to_a_search_below_the_minor_that_holds_one() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-below");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let wirings = handed_over(&project, 4, (http.clone(), &settings(USENET, ""))).await;

    assert!(
        matches!(yours(&wirings).map(|one| &one.state), Some(State::Unmatched { reason })
            if reason.contains("Usenet") && reason.contains("lemonfiber seed")),
        "{wirings:?}"
    );
    assert!(handed_yours(&http).is_empty());
}

#[tokio::test]
async fn an_indexer_is_not_handed_to_a_search_below_the_minor_that_adds_indexers() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-unadding");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let wirings = handed_over(&project, 2, (http.clone(), &settings(TORRENTS, ""))).await;

    assert!(
        matches!(yours(&wirings).map(|one| &one.state), Some(State::Unmatched { reason })
            if reason.contains("does not declare indexer.search@1/add_indexer")
                && reason.contains("your indexer indexer.example")),
        "{wirings:?}"
    );
    assert!(!http.asked_for("t=caps"));
    assert!(handed_yours(&http).is_empty());
}

#[tokio::test]
async fn an_indexer_whose_categories_cannot_be_read_is_not_handed_and_the_key_is_said_nowhere() {
    for (caps, refused) in [
        (
            Answer::reply(
                200,
                r#"<error code="100" description="Incorrect key the-operators-own-key"/>"#,
            ),
            true,
        ),
        (
            Answer::unreached(
                "connecting to https://indexer.example/api?t=caps&apikey=the-operators-own-key failed",
            ),
            false,
        ),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("operators-caps");
        let http = indexing(caps, answered(&IndexerAdded::Added));

        let wirings = handed_over(&project, 5, (http.clone(), &settings(TORRENTS, ""))).await;

        let state = yours(&wirings).map(|one| one.state.clone());
        assert!(
            matches!(
                (&state, refused),
                (Some(State::Failed { .. }), true) | (Some(State::Skipped { .. }), false)
            ),
            "{wirings:?}"
        );
        assert!(handed_yours(&http).is_empty());
        assert!(!leaks(&wirings, &http), "{wirings:?}");
    }
}

#[tokio::test]
async fn an_indexer_lemonfiber_may_not_reach_is_not_asked_its_categories() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-unreached");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));
    let fillers = beside(&project, 5);

    let wirings = handing(
        &project,
        &fillers,
        (http.clone(), &settings(TORRENTS, "")),
        &mut Baseline::new(),
        |ctx| {
            ctx.settings.reaching =
                crate::config::Reaching::without(crate::config::REACH_INDEXER_KEY);
        },
    )
    .await;

    assert!(
        matches!(yours(&wirings).map(|one| &one.state), Some(State::Unmatched { reason })
            if reason.contains("config set LEMONFIBER_REACH_INDEXER")),
        "{wirings:?}"
    );
    assert!(!http.asked_for("t=caps"));
}

/// The search a third-party plugin's, declaring `indexer.search@1.5`, its plugin holding
/// the operator's grant of the indexer key where `granted`.
fn third_party(project: &std::path::Path, granted: bool) -> crate::wiring::Fillers {
    let mut search = contracted(SEARCHING, SEARCH, "indexer.search");
    for placed in &mut search.services {
        placed.speaks = vec!["indexer.search@1.5".to_owned()];
    }
    if granted {
        search.granted = vec![crate::plugin::Grant {
            credential: crate::wiring::INDEXER_KEY.setting.to_owned(),
            owner: crate::plugin::Owner::Operator,
            serves: crate::wiring::INDEXER_KEY.capability.to_owned(),
            asks: Some(SEARCH.to_owned()),
            at: Some(crate::instant::Instant::from_seconds(1)),
        }];
    }
    fillers_trusting(Vec::new(), &[search], project, &[])
}

#[tokio::test]
async fn a_third_party_search_waits_for_the_operators_grant_of_the_key() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-stranger");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let wirings = handing(
        &project,
        &third_party(&project, false),
        (http.clone(), &settings(TORRENTS, "")),
        &mut Baseline::new(),
        |_| {},
    )
    .await;

    assert_eq!(
        yours(&wirings).map(|one| &one.state),
        Some(&State::NotGranted {
            credential: "INDEXER_APIKEY".to_owned(),
            cure: format!("lemonfiber credentials grant {SEARCHING} INDEXER_APIKEY"),
        }),
        "{wirings:?}"
    );
    assert!(!http.asked_for("t=caps"));
    assert!(handed_yours(&http).is_empty());
}

#[tokio::test]
async fn a_third_party_search_the_operator_granted_the_key_is_handed_the_indexer() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-granted");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let wirings = handing(
        &project,
        &third_party(&project, true),
        (http.clone(), &settings(TORRENTS, "")),
        &mut Baseline::new(),
        |_| {},
    )
    .await;

    assert_eq!(
        yours(&wirings).map(|one| &one.state),
        Some(&State::Wired),
        "{wirings:?}"
    );
    assert_eq!(handed_yours(&http).len(), 1);
    assert!(!leaks(&wirings, &http));
}

#[tokio::test]
async fn an_indexer_with_no_host_is_named_and_handed_nowhere() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-hostless");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let wirings = handed_over(
        &project,
        5,
        (
            http.clone(),
            &format!("{TORRENTS}\nINDEXER_URL=not an address\nINDEXER_APIKEY={KEY}\n"),
        ),
    )
    .await;

    assert!(
        matches!(yours(&wirings).map(|one| &one.state), Some(State::Unmatched { reason })
            if reason.contains("INDEXER_URL")),
        "{wirings:?}"
    );
    assert!(handed_yours(&http).is_empty());
}

#[tokio::test]
async fn no_indexer_is_handed_where_the_stack_downloads_over_nothing_or_holds_no_key() {
    for env in [settings("", ""), format!("{TORRENTS}\nINDEXER_URL={URL}\n")] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("operators-none");
        let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

        let wirings = handed_over(&project, 5, (http.clone(), &env)).await;

        assert!(yours(&wirings).is_none(), "{wirings:?}");
        assert!(!http.asked_for("t=caps"));
    }
}

#[tokio::test]
async fn no_indexer_is_handed_where_the_stack_keeps_no_settings_file() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-unsettled");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));
    let fillers = beside(&project, 5);

    let wirings = handing(
        &project,
        &fillers,
        (http.clone(), &settings(TORRENTS, "")),
        &mut Baseline::new(),
        |ctx| ctx.settings.env_file = None,
    )
    .await;

    assert!(yours(&wirings).is_none(), "{wirings:?}");
    assert!(!http.asked_for("t=caps"));
}

#[tokio::test]
async fn the_indexer_lemonfiber_registered_at_an_earlier_host_is_taken_out() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-moved");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));
    let fillers = beside(&project, 5);
    let mut baseline = Baseline::new();
    baseline.record(
        SEARCH,
        "source key: lemonfiber: old.example",
        "a-fingerprint",
        crate::instant::Instant::from_seconds(1_793_404_800),
    );

    let wirings = handing(
        &project,
        &fillers,
        (http.clone(), &settings(TORRENTS, "")),
        &mut baseline,
        |_| {},
    )
    .await;

    let removed: Vec<IndexerRemoval> = asked_at(&http.requests(), REMOVE_INDEXER)
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("removal")?.clone()).ok())
        .collect();
    let names: Vec<&str> = removed.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["lemonfiber: old.example"], "{wirings:?}");
    assert!(
        baseline
            .expected(SEARCH, &format!("source key: {YOURS}"))
            .is_some()
    );
}

#[tokio::test]
async fn the_operators_indexer_is_not_handed_under_a_name_a_source_is_registered_as() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-alike");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));
    let fillers = beside(&project, 5);
    let ctx = contracted_ctx(&project, SOURCE, true, http.clone());
    holding(&project, &settings(TORRENTS, ""));
    let configured = super::super::super::sourcing::operators::configured(&ctx);
    let mut baseline = Baseline::new();

    let wiring =
        match fillers.filling(lemonfiber_contract::capabilities::indexer::search::CAPABILITY) {
            Some((indexer, _)) => {
                super::super::super::sourcing::operators::seeded(
                    &ctx,
                    &fillers,
                    (indexer, &mut baseline),
                    &configured,
                    &["LEMONFIBER: indexer.example"],
                )
                .await
            }
            None => None,
        };

    assert!(
        matches!(wiring.map(|one| one.state), Some(State::Unmatched { reason })
            if reason.contains("neither")),
    );
    assert!(handed_yours(&http).is_empty());
}

/// What a `config set` of the operator's indexer reports among `fillers` over `http` with
/// the settings `env`, and the baseline it leaves.
async fn set_over(
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
    (http, env): (Arc<Fake>, &str),
) -> (Vec<crate::credential::Propagation>, Baseline) {
    set_rehearsing(project, fillers, (http, env), false).await
}

/// The same, rehearsing where `rehearsing`.
async fn set_rehearsing(
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
    (http, env): (Arc<Fake>, &str),
    rehearsing: bool,
) -> (Vec<crate::credential::Propagation>, Baseline) {
    let mut ctx = contracted_ctx(project, SOURCE, true, http);
    ctx.dry_run = rehearsing;
    holding(project, env);
    let at = crate::plugin::key_file(project, SEARCH);
    let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
    let _ = std::fs::write(&at, crate::test_support::CONTRACTED_KEY);
    ctx.seams.engine = Arc::new(crate::test_support::contracted_engine(&[SOURCE, SEARCH]));
    let reached = super::super::super::sourcing::operators::propagated(&ctx, fillers).await;
    (
        reached,
        super::super::super::load_baseline(&ctx).starting().0,
    )
}

#[tokio::test]
async fn a_config_set_hands_the_indexer_on_at_once_and_reports_the_aggregator_updated() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-set");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Changed));

    let (reached, kept) = set_over(
        &project,
        &beside(&project, 5),
        (http.clone(), &settings(TORRENTS, "")),
    )
    .await;

    assert!(
        matches!(reached.as_slice(), [one] if one.reach == crate::credential::Reach::Updated
            && one.consumer.contains("the indexer aggregator")),
        "{reached:?}"
    );
    assert_eq!(handed_yours(&http).len(), 1);
    assert!(
        kept.expected(SEARCH, &format!("source key: {YOURS}"))
            .is_some()
    );
}

#[tokio::test]
async fn a_config_set_the_aggregator_did_not_take_is_reported_not_updated_with_why() {
    for (env, fillers_minor, said) in [
        (settings(USENET, ""), 4, "Usenet"),
        (settings(BOTH, ""), 5, "INDEXER_PROTOCOL"),
        (
            format!("{TORRENTS}\nINDEXER_URL=not an address\nINDEXER_APIKEY={KEY}\n"),
            5,
            "INDEXER_URL",
        ),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new("operators-set-failed");
        let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

        let (reached, _) = set_over(
            &project,
            &beside(&project, fillers_minor),
            (http.clone(), &env),
        )
        .await;

        assert!(
            matches!(reached.as_slice(), [one] if matches!(&one.reach,
                crate::credential::Reach::Failed { detail } if detail.why().contains(said))),
            "{said}: {reached:?}"
        );
        assert!(handed_yours(&http).is_empty());
    }
}

#[tokio::test]
async fn a_config_set_names_the_grant_a_third_party_search_waits_for() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-set-stranger");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let (reached, _) = set_over(
        &project,
        &third_party(&project, false),
        (http.clone(), &settings(TORRENTS, "")),
    )
    .await;

    assert!(
        matches!(reached.as_slice(), [one] if matches!(&one.reach,
            crate::credential::Reach::Failed { detail } if detail.why().contains("third-party")
                && detail.why().contains(&format!("lemonfiber credentials grant {SEARCHING} INDEXER_APIKEY")))),
        "{reached:?}"
    );
    assert!(!http.asked_for("t=caps"));
    assert!(handed_yours(&http).is_empty());
}

#[tokio::test]
async fn a_config_set_reports_nothing_where_there_is_no_indexer_search_or_no_indexer() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-set-nothing");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));
    let unsearched = fillers_trusting(Vec::new(), &[], &project, &[]);

    let (alone, _) = set_over(
        &project,
        &unsearched,
        (http.clone(), &settings(TORRENTS, "")),
    )
    .await;
    let (unset, _) = set_over(&project, &beside(&project, 5), (http.clone(), TORRENTS)).await;

    assert!(alone.is_empty(), "{alone:?}");
    assert!(unset.is_empty(), "{unset:?}");
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_config_set_a_refusing_aggregator_answers_is_reported_with_its_words() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-set-refused");
    let http = indexing(Answer::reply(200, CAPS), refused(Kind::Refused));

    let (reached, _) = set_over(
        &project,
        &beside(&project, 5),
        (http, &settings(TORRENTS, "")),
    )
    .await;

    assert!(
        matches!(reached.as_slice(), [one] if matches!(one.reach, crate::credential::Reach::Failed { .. })),
        "{reached:?}"
    );
}

#[tokio::test]
async fn an_aggregator_only_asked_what_it_would_take_is_not_reported_updated() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-set-rehearsed");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Added));

    let (reached, kept) = set_rehearsing(
        &project,
        &beside(&project, 5),
        (http.clone(), &settings(TORRENTS, "")),
        true,
    )
    .await;

    assert!(
        matches!(reached.as_slice(), [one] if matches!(&one.reach,
            crate::credential::Reach::Failed { detail } if detail.why().contains("did not say"))),
        "{reached:?}"
    );
    assert!(handed_yours(&http).iter().all(|one| one.dry_run));
    assert!(
        kept.expected(SEARCH, &format!("source key: {YOURS}"))
            .is_none()
    );
}

#[tokio::test]
async fn a_config_set_hands_an_unmanaged_indexer_search_nothing_and_says_it_was_not_updated() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("operators-unmanaged");
    let http = indexing(Answer::reply(200, CAPS), answered(&IndexerAdded::Changed));
    let fillers = beside(&project, 5).leaving([SEARCH.to_owned()].into());

    let (reached, _) = set_over(&project, &fillers, (http.clone(), &settings(TORRENTS, ""))).await;

    assert!(
        matches!(reached.as_slice(), [one] if one.consumer.contains("the indexer aggregator")
            && matches!(&one.reach, crate::credential::Reach::Failed { detail }
                if detail.why() == crate::unmanaged::UNWRITTEN)),
        "{reached:?}"
    );
    assert!(handed_yours(&http).is_empty());
}
