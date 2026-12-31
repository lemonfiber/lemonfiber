use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::probing::Probing;
use lemonfiber_fixtures::scratch::Scratch;
use serde_json::{json, Value};

use super::super::fixtures::{answered, bare, down, installed, ready, unkeyed};
use super::placing::on_host;
use super::{answered as cross_seeded, state};
use crate::app::{CrossSeedAction, Ctx, Outcome};
use crate::error::codes::{automation, xseed};
use crate::instant::Instant;
use crate::model::{ClientStanding, CrossSeedReport, CrossSeedState, ProofState, Searched};
use crate::ports::docker::Mounted;
use crate::ports::service::{
    CredentialTaken, CrossSeedIndexer, CrossSeedPass, IndexerAnswered, IndexerCredential,
};

mod testing;
mod waiting;

/// The service the cross-seed tool runs as.
const TOOL: &str = "cross-seed";

/// Where the tool links its matches, inside its container.
const LINKS: &str = "/data/cross-seed";

/// The root it searches, inside its container.
const TORRENTS: &str = "/data/torrents";

/// The library mounted into the tool, on this machine.
const LIBRARY: &str = "/srv/media";

/// The tool's credentials: the client's as `client`, and one indexer's accepted.
fn credentials(client: &Value) -> Value {
    json!({
        "client": client,
        "indexers": [{ "name": "tracker", "credential": { "state": "accepted" } }],
    })
}

/// A pass that ended, having asked one indexer that answered.
fn ended() -> Value {
    json!({
        "started": 1_000, "ended": 2_000, "dry_run": false,
        "indexers": [{ "name": "tracker", "answered": { "state": "answered" } }],
    })
}

/// One local item with one match decided as `decision`.
fn matched(decision: &Value) -> Value {
    json!([{ "item": "Sintel", "matches": [{ "tracker": "tracker", "decision": decision }] }])
}

/// An item the client holds, matched on an indexer.
fn found() -> Value {
    json!({ "state": "matched", "item": "Sintel", "indexer": "tracker", "directory": TORRENTS })
}

/// What a tool tested with a file answers, `left` still in the client.
fn file_matched(left: &Value) -> Value {
    json!({ "matched": { "state": "matched" }, "left": left })
}

/// Where the tool answers where it links and searches.
const PATHS: &str = "/lemonfiber/torrent.crossseed/v1/paths";

/// Where the tool starts a pass.
const SEARCH: &str = "/lemonfiber/torrent.crossseed/v1/search";

/// Where the tool answers its credentials.
const CREDENTIALS: &str = "/lemonfiber/torrent.crossseed/v1/credentials";

/// Where the tool searches for an item the client holds.
const TEST_MATCH: &str = "/lemonfiber/torrent.crossseed/v1/test_match";

/// Where the tool is tested with a file.
const TEST_FILE: &str = "/lemonfiber/torrent.crossseed/v1/test_file";

/// What a tool answering every operation answers, its client's credential `client`, an item
/// the client holds matched.
fn routes(client: &Value) -> Vec<(&'static str, Answer)> {
    let added =
        json!({ "state": "added", "link": "/data/cross-seed/Sintel.mkv", "kind": "hardlink" });
    vec![
        ready(),
        (
            PATHS,
            answered(&json!({ "link_directory": LINKS, "sources": [TORRENTS] })),
        ),
        (SEARCH, answered(&json!("started"))),
        ("/lemonfiber/torrent.crossseed/v1/pass", answered(&ended())),
        (
            "/lemonfiber/torrent.crossseed/v1/matches",
            answered(&matched(&added)),
        ),
        (CREDENTIALS, answered(&credentials(client))),
        (TEST_MATCH, answered(&found())),
        (TEST_FILE, answered(&file_matched(&Value::Null))),
    ]
}

/// A tool answering every operation, its client's credential `client`.
fn tool(client: &Value) -> Arc<Fake> {
    Fake::by_path(routes(client))
}

/// A tool whose client holds nothing, testing with a file answering `answer`.
fn empty(answer: Answer) -> Arc<Fake> {
    let mut answering = vec![
        (TEST_MATCH, answered(&json!({ "state": "nothing-held" }))),
        (TEST_FILE, answer),
    ];
    answering.extend(routes(&accepted()));
    Fake::by_path(answering)
}

/// A tool whose credential is taken, its operation at `path` answering `answer`.
fn tool_but(path: &'static str, answer: Answer) -> Arc<Fake> {
    let mut answering = vec![(path, answer)];
    answering.extend(routes(&accepted()));
    Fake::by_path(answering)
}

/// The client's credential, accepted.
fn accepted() -> Value {
    json!({ "state": "accepted" })
}

/// The client's credential, refused.
fn refused() -> Value {
    json!({ "state": "refused", "why": "401 from the client" })
}

/// A machine whose tool answers as `http` does, the library mounted at `/data` on one
/// filesystem.
fn machine(project: &Path, http: Arc<Fake>) -> Ctx {
    installed(
        project,
        TOOL,
        "torrent.crossseed",
        &[(LIBRARY, "/data")],
        http,
    )
    .with_filesystem(Arc::new(Probing::healthy()))
}

/// The report `action` answers.
async fn asked(ctx: &Ctx, action: CrossSeedAction) -> Result<CrossSeedReport, crate::error::Code> {
    match cross_seeded(ctx, action).await {
        Ok(Outcome::CrossSeed(report)) => Ok(report),
        Ok(_) => Err(crate::error::codes::read::NO_SUCH_READ),
        Err(problem) => Err(problem.code),
    }
}

#[tokio::test]
async fn a_stack_nothing_cross_seeds_for_is_refused_as_not_run() {
    let project = Scratch::new("cross-seed-not-run");
    let ctx = bare(&project, TOOL, &[], Fake::by_path(Vec::new()));

    for action in [
        CrossSeedAction::Show,
        CrossSeedAction::Search,
        CrossSeedAction::Prove,
    ] {
        assert_eq!(asked(&ctx, action).await, Err(automation::NOT_RUN));
    }
}

#[tokio::test]
async fn a_tool_never_proved_reads_unproven_however_well_its_pass_went() {
    let project = Scratch::new("cross-seed-never-proved");
    let ctx = machine(&project, tool(&accepted()));

    let report = asked(&ctx, CrossSeedAction::Show)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(report.state, CrossSeedState::Unproven);
    assert_eq!(report.proof.state, ProofState::Unproven);
    assert_eq!(report.proof.why.as_deref(), Some("its proof has not run"));
    assert_eq!(report.tool, TOOL);
    assert_eq!(report.client, ClientStanding::Accepted);
    assert_eq!(report.items.len(), 1);
    assert!(report
        .pass
        .is_some_and(|pass| pass.ended == Some(Instant::from_seconds(2_000))));
}

/// The report proving `ctx`'s wiring answers.
async fn proved(ctx: &Ctx) -> CrossSeedReport {
    asked(ctx, CrossSeedAction::Prove)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"))
}

/// Why the wiring of `ctx` is not proved.
async fn unproved(ctx: &Ctx) -> (ProofState, String) {
    let proof = proved(ctx).await.proof;
    (proof.state, proof.why.unwrap_or_default())
}

#[tokio::test]
async fn a_test_another_run_is_in_the_middle_of_is_left_to_it() {
    let project = Scratch::new("cross-seed-held");
    let ctx = machine(&project, tool(&accepted()));
    let record =
        crate::app::targets::beside_env(&ctx, crate::config::paths::CROSS_SEED).unwrap_or_default();
    let held = crate::config::held::Hold::tried(&crate::config::held::beside(&record));
    assert!(held.is_some());

    let left = proved(&ctx).await;
    assert_eq!(
        (left.proof.state, left.testing),
        (ProofState::Unproven, true)
    );
    drop(held);
    let ran = proved(&ctx).await;
    assert_eq!((ran.proof.state, ran.testing), (ProofState::Working, false));
}

#[tokio::test]
async fn a_refused_client_halts_searches_until_a_proof_sees_it_taken() {
    let project = Scratch::new("cross-seed-halted");
    let refusing = machine(&project, tool(&refused()));
    assert_eq!(
        asked(&refusing, CrossSeedAction::Search).await,
        Err(xseed::HALTED)
    );

    let taking = refusing.with_http(tool(&accepted()));
    let report = asked(&taking, CrossSeedAction::Show)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert!(matches!(report.client, ClientStanding::Halted { .. }));
    assert_eq!(
        asked(&taking, CrossSeedAction::Search).await,
        Err(xseed::HALTED)
    );

    let proved = asked(&taking, CrossSeedAction::Prove)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert_eq!(proved.client, ClientStanding::Accepted);
    let searched = asked(&taking, CrossSeedAction::Search)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert_eq!(searched.searched, Some(Searched::Started));
}

#[tokio::test]
async fn a_search_is_refused_where_the_links_and_the_data_are_on_two_filesystems() {
    let project = Scratch::new("cross-seed-cross-device");
    let ctx = installed(
        &project,
        TOOL,
        "torrent.crossseed",
        &[(LIBRARY, "/data"), ("/mnt/links", LINKS)],
        tool(&accepted()),
    )
    .with_filesystem(Arc::new(Probing {
        points: vec![
            (PathBuf::from(LIBRARY), PathBuf::from(LIBRARY)),
            (PathBuf::from("/mnt/links"), PathBuf::from("/mnt")),
        ],
        ..Probing::healthy()
    }));

    let refused = cross_seeded(&ctx, CrossSeedAction::Search).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(xseed::CROSS_DEVICE)
    );
    let detail = refused
        .and_then(|problem| problem.detail)
        .unwrap_or_default();
    assert!(
        detail.contains(LINKS) && detail.contains(TORRENTS),
        "{detail}"
    );
}

#[tokio::test]
async fn a_search_on_one_filesystem_starts_a_pass() {
    let project = Scratch::new("cross-seed-one-filesystem");
    let ctx = machine(&project, tool(&accepted()));

    let report = asked(&ctx, CrossSeedAction::Search)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(report.searched, Some(Searched::Started));
}

#[tokio::test]
async fn a_rehearsed_search_asks_a_pass_that_adds_nothing_even_while_halted() {
    let project = Scratch::new("cross-seed-rehearsed");
    let mut ctx = machine(&project, tool(&refused()));
    ctx.dry_run = true;

    let report = asked(&ctx, CrossSeedAction::Search)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(report.searched, Some(Searched::Started));
    assert!(report.rehearsed);
}

#[tokio::test]
async fn a_tool_that_cannot_be_asked_starts_no_pass_halts_additions_and_proves_unknown() {
    let project = Scratch::new("cross-seed-unasked");
    let ctx = machine(&project, tool(&accepted()));
    unkeyed(&ctx, TOOL);

    let searched = asked(&ctx, CrossSeedAction::Search)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    let proved = asked(&ctx, CrossSeedAction::Prove)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert!(
        matches!(&searched.searched, Some(Searched::Unanswered { why })
            if why.ends_with("cannot be asked over torrent.crossseed")),
        "{:?}",
        searched.searched
    );
    assert!(
        matches!(&searched.client, ClientStanding::Halted { why } if why.contains("could not be read")),
        "{:?}",
        searched.client
    );
    assert!(searched.pass.is_none() && searched.items.is_empty());
    assert_eq!(proved.proof.state, ProofState::Unknown);
}

#[tokio::test]
async fn credentials_that_cannot_be_read_halt_additions_and_refuse_a_search() {
    let project = Scratch::new("cross-seed-no-credentials");
    let ctx = machine(&project, tool_but(CREDENTIALS, down()));

    let shown = asked(&ctx, CrossSeedAction::Show)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert!(
        matches!(&shown.client, ClientStanding::Halted { why } if why.contains("could not be read")),
        "{:?}",
        shown.client
    );
    assert_eq!(
        asked(&ctx, CrossSeedAction::Search).await,
        Err(xseed::HALTED)
    );
}

#[tokio::test]
async fn a_search_is_refused_where_the_links_or_a_source_cannot_be_placed() {
    let elsewhere = answered(&json!({ "link_directory": LINKS, "sources": ["/elsewhere"] }));
    let mut untold = Probing::healthy();
    untold.facts.point = PathBuf::new();
    for (name, http, filesystem, said) in [
        (
            "cross-seed-paths-unread",
            tool_but(PATHS, down()),
            Probing::healthy(),
            "could not be read",
        ),
        (
            "cross-seed-source-unmounted",
            tool_but(PATHS, elsewhere),
            Probing::healthy(),
            "/elsewhere is on no mount",
        ),
        (
            "cross-seed-filesystem-untold",
            tool(&accepted()),
            untold,
            "could not be told",
        ),
    ] {
        let project = Scratch::new(name);
        let ctx = installed(
            &project,
            TOOL,
            "torrent.crossseed",
            &[(LIBRARY, "/data")],
            http,
        )
        .with_filesystem(Arc::new(filesystem));

        let refused = cross_seeded(&ctx, CrossSeedAction::Search).await.err();

        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(xseed::CROSS_DEVICE),
            "{name}"
        );
        let detail = refused
            .and_then(|problem| problem.detail)
            .unwrap_or_default();
        assert!(detail.contains(said), "{name}: {detail}");
    }
}

#[tokio::test]
async fn mounts_that_cannot_be_read_are_said_rather_than_linked_across() {
    let project = Scratch::new("cross-seed-mounts");
    let ctx = machine(&project, tool(&accepted()));
    let (_, _, fillers) =
        crate::seed::run::read_managed(&ctx).unwrap_or_else(|problem| unreachable!("{problem:?}"));
    let (filler, _) = fillers
        .filling("torrent.crossseed")
        .unwrap_or_else(|| unreachable!("nothing fills torrent.crossseed"));
    let paths = crate::ports::service::CrossSeedPaths {
        link_directory: LINKS.to_owned(),
        sources: vec![TORRENTS.to_owned()],
    };
    let mut stopped = ctx.clone();
    stopped.seams.engine = Arc::new(crate::test_support::contracted_engine(&["another"]));
    let mut unlisted = ctx.clone();
    unlisted.seams.engine = Arc::new(
        crate::test_support::contracted_engine(&[TOOL])
            .refusing(&[lemonfiber_fixtures::support::Question::List]),
    );

    let not_running = super::placing::apart(&stopped, filler, &paths).await;
    let unread = super::placing::apart(&unlisted, filler, &paths).await;

    assert!(
        not_running.as_deref().is_some_and(
            |why| why == format!("{TOOL} is not running, so its mounts could not be read")
        ),
        "{not_running:?}"
    );
    assert!(
        unread
            .as_deref()
            .is_some_and(|why| why.starts_with("its mounts could not be read: ")),
        "{unread:?}"
    );
}

#[tokio::test]
async fn a_search_answers_a_pass_already_running_or_one_the_tool_failed_to_start() {
    let project = Scratch::new("cross-seed-busy");
    let busy = machine(&project, tool_but(SEARCH, answered(&json!("busy"))));
    let failed_project = Scratch::new("cross-seed-search-failed");
    let failed = machine(&failed_project, tool_but(SEARCH, down()));

    let running = asked(&busy, CrossSeedAction::Search)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    let unstarted = asked(&failed, CrossSeedAction::Search)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(running.searched, Some(Searched::Busy));
    assert!(
        matches!(unstarted.searched, Some(Searched::Unanswered { .. })),
        "{:?}",
        unstarted.searched
    );
}

#[tokio::test]
async fn every_way_the_proof_falls_short_is_kept_with_why() {
    let refused_indexer = json!({
        "client": accepted(),
        "indexers": [{ "name": "tracker", "credential": { "state": "refused", "why": "banned" } }],
    });
    for (n, (path, answer, state, said)) in [
        (
            super::super::fixtures::READY,
            Answer::reply(200, "false"),
            ProofState::Unproven,
            "it does not answer ready",
        ),
        (
            super::super::fixtures::READY,
            down(),
            ProofState::Unknown,
            "",
        ),
        (CREDENTIALS, down(), ProofState::Unknown, ""),
        (
            CREDENTIALS,
            answered(&credentials(&refused())),
            ProofState::Unproven,
            "the torrent client refuses its credential: 401 from the client",
        ),
        (
            CREDENTIALS,
            answered(&refused_indexer),
            ProofState::Unproven,
            "the indexer tracker refuses its credential: banned",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let project = Scratch::new(&format!("cross-seed-proof-{n}"));
        let ctx = machine(&project, tool_but(path, answer));

        let report = asked(&ctx, CrossSeedAction::Prove)
            .await
            .unwrap_or_else(|code| unreachable!("refused with {code}"));

        assert_eq!(report.proof.state, state, "case {n}");
        let why = report.proof.why.unwrap_or_default();
        assert!(why.contains(said), "case {n}: {why}");
    }
}

#[test]
fn a_proved_tool_reads_its_pass_and_its_credentials() {
    let pass = |ended: Option<Instant>, answered: IndexerAnswered| CrossSeedPass {
        started: Instant::from_seconds(1),
        ended,
        dry_run: false,
        indexers: vec![CrossSeedIndexer {
            name: "tracker".to_owned(),
            answered,
        }],
    };
    let taken = ClientStanding::Accepted;
    let working = ProofState::Working;
    assert_eq!(
        state(working, None, &[], &taken, &[]),
        CrossSeedState::Ready
    );
    assert_eq!(
        state(
            working,
            Some(&pass(None, IndexerAnswered::Answered)),
            &[],
            &taken,
            &[]
        ),
        CrossSeedState::Searching
    );
    let failed = IndexerAnswered::Failed {
        why: "timed out".to_owned(),
    };
    assert_eq!(
        state(
            working,
            Some(&pass(Some(Instant::from_seconds(2)), failed)),
            &[],
            &taken,
            &[]
        ),
        CrossSeedState::Degraded
    );
    let refusing = [IndexerCredential {
        name: "tracker".to_owned(),
        credential: CredentialTaken::Refused {
            why: "401".to_owned(),
        },
    }];
    assert_eq!(
        state(working, None, &[], &taken, &refusing),
        CrossSeedState::Degraded
    );
    assert_eq!(
        state(
            working,
            Some(&pass(
                Some(Instant::from_seconds(2)),
                IndexerAnswered::Answered
            )),
            &[],
            &taken,
            &[]
        ),
        CrossSeedState::NoMatch
    );
    assert_eq!(
        state(ProofState::Unknown, None, &[], &taken, &[]),
        CrossSeedState::Unproven
    );
}

#[test]
fn a_path_inside_the_container_is_found_beneath_its_deepest_mount() {
    let mounts = [
        Mounted {
            source: PathBuf::from(LIBRARY),
            destination: PathBuf::from("/data"),
        },
        Mounted {
            source: PathBuf::from("/mnt/links"),
            destination: PathBuf::from(LINKS),
        },
    ];

    assert_eq!(
        on_host(&mounts, Path::new("/data/torrents/a")),
        Some(PathBuf::from("/srv/media/torrents/a"))
    );
    assert_eq!(
        on_host(&mounts, Path::new("/data/cross-seed/a")),
        Some(PathBuf::from("/mnt/links/a"))
    );
    assert_eq!(on_host(&mounts, Path::new("/config")), None);
}

/// A near miss or a partial match that cannot be read is said, never shown as none.
#[tokio::test]
async fn what_the_tool_does_not_answer_is_said_and_not_shown_as_nothing() {
    for (path, what) in [
        ("/lemonfiber/torrent.crossseed/v1/pass", "the last pass"),
        (
            "/lemonfiber/torrent.crossseed/v1/matches",
            "what it decided for each match",
        ),
    ] {
        let project = Scratch::new("cross-seed-not-read");
        let ctx = machine(&project, tool_but(path, Answer::reply(500, "")));

        let report = asked(&ctx, CrossSeedAction::Show)
            .await
            .unwrap_or_else(|code| unreachable!("refused with {code}"));

        assert!(
            matches!(report.unread.as_slice(), [one] if one.starts_with(what)),
            "{what}: {:?}",
            report.unread
        );
    }
}

/// Each decision that adds nothing reaches the operator with what it says: how the layout
/// differs, and which pieces are missing.
#[tokio::test]
async fn a_near_miss_and_a_partial_match_are_answered_with_what_they_lack() {
    for decision in [
        json!({ "state": "near-miss", "difference": "an enclosing folder" }),
        json!({ "state": "partial", "missing": ["e01"] }),
    ] {
        let project = Scratch::new("cross-seed-lacking");
        let answer = answered(&matched(&decision));
        let http = tool_but("/lemonfiber/torrent.crossseed/v1/matches", answer);

        let report = asked(&machine(&project, http), CrossSeedAction::Show)
            .await
            .unwrap_or_else(|code| unreachable!("refused with {code}"));

        let said: Vec<_> = report
            .items
            .iter()
            .flat_map(|item| &item.matches)
            .map(|one| serde_json::to_value(&one.decision).unwrap_or_default())
            .collect();
        assert_eq!(said, [decision]);
        assert!(report.unread.is_empty(), "{:?}", report.unread);
    }
}
