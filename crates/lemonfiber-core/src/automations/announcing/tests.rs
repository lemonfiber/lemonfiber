use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use serde_json::{Value, json};

use super::super::fixtures::{answered, bare, down, installed, ready, unkeyed};
use super::{Kept, LONGEST_LINE, answered as announced, kept, state};
use crate::app::{AnnounceAction, Ctx, Outcome};
use crate::error::codes::{announce, automation};
use crate::instant::Instant;
use crate::model::{AnnounceReport, AnnounceState, FilterRead, ProofState, Reloaded, Replayed};
use crate::ports::service::{
    AnnounceChannel, AnnounceChannelState, AnnounceDestination, AnnounceFilter, CredentialTaken,
};

/// The service the announce watcher runs as.
const WATCHER: &str = "autobrr";

/// The filter every case names.
const FILTER: &str = "films";

/// The line a filter last matched.
const LINE: &str = "New Torrent: Sintel.2010.1080p.BluRay";

/// A day, in seconds.
const DAY: u64 = crate::instant::DAY;

/// One filter, enabled, last matching at `matched`.
fn filter(matched: Option<i64>) -> Value {
    json!({
        "name": FILTER, "enabled": true, "destination": "qbittorrent", "cap": null,
        "grabs": 0, "capped": false, "last_matched": matched,
    })
}

/// Where the watcher answers its filters.
const FILTERS: &str = "/lemonfiber/release.announce/v1/filters";

/// Where the watcher answers its destinations.
const DESTINATIONS: &str = "/lemonfiber/release.announce/v1/destinations";

/// Where the watcher reads its filters again.
const RELOAD: &str = "/lemonfiber/release.announce/v1/reload";

/// Where the watcher decides a line.
const REPLAY: &str = "/lemonfiber/release.announce/v1/replay";

/// Where the watcher answers the line a filter last matched.
const LAST_MATCHED: &str = "/lemonfiber/release.announce/v1/last_matched";

/// What a watcher that cannot decide a line without grabbing it answers a replay.
fn unsupported() -> Answer {
    Answer::served(
        500,
        crate::ports::http::PROBLEM,
        json!({ "type": "unsupported", "detail": "a replay grabs", "own_words": true }).to_string(),
    )
}

/// What a watcher answering every read answers, its filter last matching at `matched`, and
/// a replay deciding as `replayed` does.
fn watching(matched: Option<i64>, replayed: Answer) -> Vec<(&'static str, Answer)> {
    vec![
        ready(),
        (
            "/lemonfiber/release.announce/v1/channels",
            answered(&json!([{
                "network": "irc.tracker", "name": "#announce", "tracker": "tracker",
                "state": "connected", "last_line": null,
            }])),
        ),
        (FILTERS, answered(&json!([filter(matched)]))),
        ("/lemonfiber/release.announce/v1/held", answered(&json!([]))),
        (
            "/lemonfiber/release.announce/v1/unparsed",
            answered(&json!({ "lines": 3 })),
        ),
        (
            DESTINATIONS,
            answered(&json!([{ "name": "qbittorrent", "credential": { "state": "accepted" } }])),
        ),
        (RELOAD, answered(&json!([filter(matched)]))),
        (REPLAY, replayed),
        (
            LAST_MATCHED,
            answered(&json!({ "line": LINE, "tracker": "tracker", "filter": FILTER, "at": 1_000 })),
        ),
    ]
}

/// A watcher answering every read, its filter last matching at `matched`, and a replay
/// deciding as `replayed` does.
fn watcher(matched: Option<i64>, replayed: Answer) -> Arc<Fake> {
    Fake::by_path(watching(matched, replayed))
}

/// A watcher whose last match its filter catches again, its operation at `path` answering
/// `answer`.
fn watcher_but(path: &'static str, answer: Answer) -> Arc<Fake> {
    let mut answering = vec![(path, answer)];
    answering.extend(watching(Some(1_000), caught(FILTER)));
    Fake::by_path(answering)
}

/// A replay caught by `filter`.
fn caught(filter: &str) -> Answer {
    answered(&json!({ "state": "caught", "filter": filter }))
}

/// A machine whose watcher answers as `http` does.
fn machine(project: &std::path::Path, http: Arc<Fake>) -> Ctx {
    installed(project, WATCHER, "release.announce", &[], http)
}

/// The report `action` answers, or the code it is refused with.
async fn asked(ctx: &Ctx, action: AnnounceAction) -> Result<AnnounceReport, crate::error::Code> {
    match announced(ctx, action).await {
        Ok(Outcome::Announce(report)) => Ok(report),
        Ok(_) => Err(crate::error::codes::read::NO_SUCH_READ),
        Err(problem) => Err(problem.code),
    }
}

/// A replay of `line`, against `filter` where one is named.
fn replay(line: &str, filter: Option<&str>) -> AnnounceAction {
    AnnounceAction::Replay {
        line: line.to_owned(),
        tracker: "tracker".to_owned(),
        filter: filter.map(str::to_owned),
    }
}

#[tokio::test]
async fn a_stack_nothing_watches_announces_for_is_refused_as_not_run() {
    let project = Scratch::new("announce-not-run");
    let ctx = bare(&project, WATCHER, &[], Fake::by_path(Vec::new()));

    for action in [
        AnnounceAction::Show,
        AnnounceAction::Reload,
        replay(LINE, None),
        AnnounceAction::Prove,
    ] {
        assert_eq!(asked(&ctx, action).await, Err(automation::NOT_RUN));
    }
}

#[tokio::test]
async fn a_replay_naming_no_line_or_too_long_a_one_is_refused_and_asks_nothing() {
    let project = Scratch::new("announce-no-line");
    let ctx = machine(&project, watcher(None, caught(FILTER)));

    assert_eq!(asked(&ctx, replay(" ", None)).await, Err(announce::NO_LINE));
    let long = "a".repeat(LONGEST_LINE + 1);
    assert_eq!(
        asked(&ctx, replay(&long, None)).await,
        Err(announce::NO_LINE)
    );
    assert!(
        asked(&ctx, replay(&"a".repeat(LONGEST_LINE), None))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_replay_naming_a_filter_not_loaded_is_refused() {
    let project = Scratch::new("announce-no-such-filter");
    let ctx = machine(&project, watcher(None, caught(FILTER)));

    assert_eq!(
        asked(&ctx, replay(LINE, Some("series"))).await,
        Err(announce::NO_SUCH_FILTER)
    );
    let report = asked(&ctx, replay(LINE, Some(FILTER)))
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert_eq!(
        report.replayed,
        Some(Replayed::Caught {
            filter: FILTER.to_owned()
        })
    );
}

#[tokio::test]
async fn a_watcher_that_cannot_replay_without_grabbing_says_so() {
    let project = Scratch::new("announce-unsupported");
    let ctx = machine(&project, watcher(None, unsupported()));

    let report = asked(&ctx, replay(LINE, None))
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert!(
        matches!(report.replayed, Some(Replayed::Unsupported { .. })),
        "{:?}",
        report.replayed
    );
}

#[tokio::test]
async fn the_line_last_matched_caught_again_by_its_filter_proves_the_wiring() {
    let project = Scratch::new("announce-proved");
    let ctx = machine(&project, watcher(Some(1_000), caught(FILTER)));

    let report = asked(&ctx, AnnounceAction::Prove)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(report.proof.state, ProofState::Working);
    assert_eq!(report.state, AnnounceState::Ready);
    assert_eq!(report.unparsed, 3);
}

#[tokio::test]
async fn the_line_last_matched_caught_by_another_filter_leaves_it_unproven() {
    let project = Scratch::new("announce-another-filter");
    let ctx = machine(&project, watcher(Some(1_000), caught("series")));

    let report = asked(&ctx, AnnounceAction::Prove)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(report.proof.state, ProofState::Unproven);
    assert_eq!(
        report.proof.why.as_deref(),
        Some("the line films matched is caught by series when replayed")
    );
    assert_eq!(report.state, AnnounceState::Unproven);
}

#[tokio::test]
async fn a_reload_answers_how_many_filters_it_loaded_and_keeps_when() {
    let project = Scratch::new("announce-reload");
    let ctx = machine(&project, watcher(None, caught(FILTER)));

    let report = asked(&ctx, AnnounceAction::Reload)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(report.reloaded, Some(Reloaded::Loaded { filters: 1 }));
    let held: Kept = kept::beside(&ctx, crate::config::paths::ANNOUNCE);
    assert_eq!(held.loaded.get(FILTER), Some(&ctx.seconds()));
}

#[tokio::test]
async fn a_filter_reads_silent_only_once_a_window_has_passed_since_it_loaded_or_matched() {
    let project = Scratch::new("announce-silent");
    let ctx = machine(&project, Fake::by_path(Vec::new()));
    let today = i64::try_from(ctx.seconds()).unwrap_or_default();
    let long_ago = today - i64::try_from(8 * DAY).unwrap_or_default();

    let fresh = machine(&project, watcher(Some(long_ago), caught(FILTER)));
    let report = asked(&fresh, AnnounceAction::Show)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert!(
        !report.filters.iter().any(|one| one.silent),
        "loaded just now"
    );

    kept::amend_beside(&fresh, crate::config::paths::ANNOUNCE, |kept: &mut Kept| {
        kept.loaded.insert(FILTER.to_owned(), 0);
    });
    let report = asked(&fresh, AnnounceAction::Show)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert!(report.filters.iter().all(|one| one.silent));

    let recent = machine(&project, watcher(Some(today - 60), caught(FILTER)));
    let report = asked(&recent, AnnounceAction::Show)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert!(!report.filters.iter().any(|one| one.silent));
}

#[tokio::test]
async fn a_proved_watcher_reads_its_channels_its_destinations_and_its_caps() {
    let project = Scratch::new("announce-state");
    let ctx = machine(&project, Fake::by_path(Vec::new()));
    let now = Instant::from_seconds(ctx.seconds());
    let channel = |state: AnnounceChannelState, last_line: Option<Instant>| AnnounceChannel {
        network: "irc".to_owned(),
        name: "#announce".to_owned(),
        tracker: "tracker".to_owned(),
        state,
        last_line,
    };
    let filter = |capped: bool| FilterRead {
        filter: AnnounceFilter {
            name: FILTER.to_owned(),
            enabled: true,
            destination: "qbittorrent".to_owned(),
            cap: None,
            grabs: 0,
            capped,
            last_matched: None,
        },
        silent: false,
    };
    let refusing = [AnnounceDestination {
        name: "qbittorrent".to_owned(),
        credential: CredentialTaken::Refused {
            why: "401".to_owned(),
        },
    }];
    let working = ProofState::Working;
    let up = AnnounceChannelState::Connected;
    let down = AnnounceChannelState::Disconnected;

    assert_eq!(
        state(&ctx, ProofState::Unknown, &[], &[], &[]),
        AnnounceState::Unproven
    );
    assert_eq!(
        state(&ctx, working, &[channel(down, None)], &[], &[]),
        AnnounceState::Disconnected
    );
    assert_eq!(
        state(
            &ctx,
            working,
            &[channel(up, None), channel(down, None)],
            &[],
            &[]
        ),
        AnnounceState::Degraded
    );
    assert_eq!(
        state(&ctx, working, &[channel(up, None)], &[], &refusing),
        AnnounceState::Degraded
    );
    assert_eq!(
        state(&ctx, working, &[channel(up, None)], &[filter(true)], &[]),
        AnnounceState::Holding
    );
    assert_eq!(
        state(
            &ctx,
            working,
            &[channel(up, Some(now.earlier(60)))],
            &[filter(false)],
            &[]
        ),
        AnnounceState::Watching
    );
    assert_eq!(
        state(
            &ctx,
            working,
            &[channel(up, Some(now.earlier(7_200)))],
            &[filter(false)],
            &[]
        ),
        AnnounceState::Ready
    );
}

#[tokio::test]
async fn a_watcher_that_cannot_be_asked_answers_why_reads_nothing_and_proves_unknown() {
    let project = Scratch::new("announce-unasked");
    let ctx = machine(&project, watcher(None, caught(FILTER)));
    unkeyed(&ctx, WATCHER);
    let unasked = |why: &str| why.ends_with("cannot be asked over release.announce");

    let reloaded = asked(&ctx, AnnounceAction::Reload)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    let replayed = asked(&ctx, replay(LINE, None))
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    let proved = asked(&ctx, AnnounceAction::Prove)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert!(
        matches!(&reloaded.reloaded, Some(Reloaded::Unanswered { why }) if unasked(why)),
        "{:?}",
        reloaded.reloaded
    );
    assert!(
        matches!(&replayed.replayed, Some(Replayed::Unanswered { why }) if unasked(why)),
        "{:?}",
        replayed.replayed
    );
    assert!(reloaded.channels.is_empty() && reloaded.filters.is_empty());
    assert_eq!(proved.proof.state, ProofState::Unknown);
    assert_eq!(asked(&ctx, replay(" ", None)).await, Err(announce::NO_LINE));
}

#[tokio::test]
async fn a_rehearsed_reload_or_proof_reads_nothing_again_and_keeps_nothing() {
    let project = Scratch::new("announce-rehearsed");
    let http = watcher(Some(1_000), caught(FILTER));
    let mut ctx = machine(&project, Arc::clone(&http));
    ctx.dry_run = true;

    let reloaded = asked(&ctx, AnnounceAction::Reload)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    let proved = asked(&ctx, AnnounceAction::Prove)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert_eq!(reloaded.reloaded, None);
    assert!(!http.asked_for(RELOAD));
    assert!(!http.asked_for(LAST_MATCHED));
    assert_eq!(proved.proof.checked, None);
}

#[tokio::test]
async fn a_reload_the_watcher_fails_says_why_and_a_filter_unread_is_replayed_anyway() {
    let project = Scratch::new("announce-reload-failed");
    let reloading = machine(&project, watcher_but(RELOAD, down()));
    let unread_project = Scratch::new("announce-filters-unread");
    let unread = machine(&unread_project, watcher_but(FILTERS, down()));

    let reloaded = asked(&reloading, AnnounceAction::Reload)
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    let replayed = asked(&unread, replay(LINE, Some(FILTER)))
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));

    assert!(
        matches!(reloaded.reloaded, Some(Reloaded::Unanswered { .. })),
        "{:?}",
        reloaded.reloaded
    );
    assert_eq!(
        replayed.replayed,
        Some(Replayed::Caught {
            filter: FILTER.to_owned()
        })
    );
}

#[tokio::test]
async fn every_decision_a_replay_comes_to_is_answered_as_the_watcher_made_it() {
    let uncaught =
        json!({ "state": "uncaught", "filters": [{ "filter": FILTER, "why": "too small" }] });
    for (n, (answer, decided)) in [
        (
            answered(&uncaught),
            Replayed::Uncaught {
                filters: vec![crate::ports::service::AnnounceUncaught {
                    filter: FILTER.to_owned(),
                    why: "too small".to_owned(),
                }],
            },
        ),
        (
            answered(&json!({ "state": "unparsed" })),
            Replayed::Unparsed,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let project = Scratch::new(&format!("announce-decided-{n}"));
        let ctx = machine(&project, watcher_but(REPLAY, answer));

        let report = asked(&ctx, replay(LINE, None))
            .await
            .unwrap_or_else(|code| unreachable!("refused with {code}"));

        assert_eq!(report.replayed, Some(decided), "case {n}");
    }
    let project = Scratch::new("announce-decided-down");
    let ctx = machine(&project, watcher_but(REPLAY, down()));
    let report = asked(&ctx, replay(LINE, None))
        .await
        .unwrap_or_else(|code| unreachable!("refused with {code}"));
    assert!(
        matches!(report.replayed, Some(Replayed::Unanswered { .. })),
        "{:?}",
        report.replayed
    );
}

#[tokio::test]
async fn every_way_the_proof_falls_short_is_kept_with_why() {
    let refused =
        json!([{ "name": "qbittorrent", "credential": { "state": "refused", "why": "401" } }]);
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
        (DESTINATIONS, down(), ProofState::Unknown, ""),
        (
            DESTINATIONS,
            answered(&refused),
            ProofState::Unproven,
            "the destination qbittorrent refuses its credential: 401",
        ),
        (
            LAST_MATCHED,
            answered(&Value::Null),
            ProofState::Unproven,
            "no filter has matched a line yet",
        ),
        (LAST_MATCHED, down(), ProofState::Unknown, ""),
        (
            REPLAY,
            answered(&json!({ "state": "unparsed" })),
            ProofState::Unproven,
            "is caught by no filter when replayed",
        ),
        (
            REPLAY,
            unsupported(),
            ProofState::Unproven,
            "it cannot decide a line without grabbing it: a replay grabs",
        ),
        (REPLAY, down(), ProofState::Unknown, ""),
    ]
    .into_iter()
    .enumerate()
    {
        let project = Scratch::new(&format!("announce-proof-{n}"));
        let ctx = machine(&project, watcher_but(path, answer));

        let report = asked(&ctx, AnnounceAction::Prove)
            .await
            .unwrap_or_else(|code| unreachable!("refused with {code}"));

        assert_eq!(report.proof.state, state, "case {n}");
        let why = report.proof.why.unwrap_or_default();
        assert!(why.contains(said), "case {n}: {why}");
    }
}
