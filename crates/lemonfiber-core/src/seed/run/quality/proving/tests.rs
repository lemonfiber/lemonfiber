use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{previewed, proved, written};
use crate::app::Ctx;
use crate::model::{ProofState, QualitySync, SyncState};
use crate::quality::{Preset, Selection};

/// What the catalogue gives every curator's preset, the sync having last run at `ran`.
fn catalogue(ran: u64) -> String {
    format!(
        r#"{{"catalogue":"read","intended":{{"formats":["WEB Tier 01"],"profiles":[{{"name":"WEB-1080p","minimum":0,"cutoff":10000,"scores":[{{"format":"WEB Tier 01","score":1700}}]}}],"ran":{ran}}}}}"#
    )
}

/// A curator holding the catalogue's one format, its profile scoring it `score`, and a
/// format of the operator's own.
fn curator(score: i32) -> String {
    format!(
        r#"{{"formats":[{{"id":1,"name":"WEB Tier 01"}},{{"id":2,"name":"Mine"}}],"profiles":[{{"id":4,"name":"WEB-1080p","minimum":0,"cutoff":10000,"scores":[{{"format":"WEB Tier 01","score":{score}}}]}}]}}"#
    )
}

/// A machine holding a sync speaking `quality.sync` and each curator's adapter keyed and
/// running, answering as `http` does.
fn machine(name: &str, http: Arc<Fake>) -> Ctx {
    machine_rehearsing(name, http, false)
}

/// The same machine, rehearsing where `dry_run`.
fn machine_rehearsing(name: &str, http: Arc<Fake>, dry_run: bool) -> Ctx {
    let mut ctx = crate::test_support::syncing::machine(name, http, dry_run);
    for curator in crate::test_support::curators::ALL {
        curator.moved_in(&ctx);
    }
    ctx.seams.engine = Arc::new(
        crate::test_support::contracted_engine(&["sync"])
            .alongside(crate::test_support::media::running())
            .alongside(crate::test_support::adapted::running(
                &crate::test_support::curators::ALL,
            )),
    );
    ctx
}

/// The preset every curator is held to.
fn selection() -> Selection {
    Selection::everywhere(Preset::default_preset())
}

/// Where the sync stands with every curator `ctx` holds.
async fn read(ctx: &Ctx) -> Vec<QualitySync> {
    let Some((_, _, fillers)) = crate::seed::run::managed(ctx) else {
        return Vec::new();
    };
    proved(ctx, &fillers, &selection()).await
}

/// Where the sync stands with each curator.
fn states(synced: &[QualitySync]) -> Vec<SyncState> {
    synced.iter().map(|one| one.state).collect()
}

#[tokio::test]
async fn a_curator_holding_what_the_catalogue_gives_is_in_sync_and_proved_working() {
    let http = Fake::by_path(vec![
        ("/intended", Answer::reply(200, catalogue(100))),
        ("/custom_formats", Answer::reply(200, curator(1_700))),
    ]);
    let ctx = machine("proving-in-sync", http);

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(
        synced.iter().all(|one| one.state == SyncState::InSync
            && one.proof.state == ProofState::Working
            && one.proof.why.is_none()
            && one.diff.formats_removed.is_empty()),
        "{synced:?}"
    );
}

#[tokio::test]
async fn a_score_nothing_wrote_differs_by_is_drift_naming_both_scores() {
    let http = Fake::by_path(vec![
        ("/intended", Answer::reply(200, catalogue(100))),
        ("/custom_formats", Answer::reply(200, curator(50))),
    ]);
    let ctx = machine("proving-drift", http);

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    for one in &synced {
        assert_eq!(one.state, SyncState::Drift);
        assert_eq!(one.proof.state, ProofState::Unproven);
        assert_eq!(
            one.differences,
            vec!["WEB-1080p gives WEB Tier 01 50 where 1700 was expected".to_owned()]
        );
        assert_eq!(one.diff.scores_changed.len(), 1);
    }
}

#[tokio::test]
async fn an_unreadable_catalogue_leaves_every_curator_unasked() {
    let http = Fake::by_path(vec![
        (
            "/intended",
            Answer::reply(200, r#"{"catalogue":"unreadable","why":"no clone"}"#),
        ),
        ("/custom_formats", Answer::reply(200, curator(1_700))),
    ]);
    let ctx = machine("proving-unreadable", Arc::clone(&http));

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced
        .iter()
        .all(|one| one.state == SyncState::SourceUnavailable
            && one.proof.state == ProofState::Unknown));
    assert!(!http
        .requests()
        .iter()
        .any(|asked| asked.url.contains("custom_formats")));
}

#[tokio::test]
async fn a_write_the_sync_has_not_run_since_waits_rather_than_failing() {
    let http = Fake::by_path(vec![
        ("/intended", Answer::reply(200, catalogue(0))),
        ("/custom_formats", Answer::reply(200, curator(50))),
    ]);
    let ctx = machine("proving-waiting", http);
    for curator in crate::test_support::curators::ALL {
        written(&ctx, curator.plugin).await;
    }

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(states(&synced)
        .iter()
        .all(|state| *state == SyncState::Waiting));
}

/// What a sync that has not fetched its catalogue yet answers for it.
const NOT_FETCHED: &str = r#"{"catalogue":"unreadable","why":"no clone"}"#;

#[tokio::test]
async fn a_write_waiting_on_an_unfetched_catalogue_whose_curator_cannot_be_read_is_unreached() {
    let ctx = machine(
        "proving-waiting-unread",
        Fake::by_path(vec![
            ("/intended", Answer::reply(200, NOT_FETCHED)),
            ("/custom_formats", Answer::reply(503, "")),
        ]),
    );
    for curator in crate::test_support::curators::ALL {
        written(&ctx, curator.plugin).await;
    }

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(states(&synced)
        .iter()
        .all(|state| *state == SyncState::Unreached));
}

#[tokio::test]
async fn an_unfetched_catalogue_after_a_confirmed_write_is_unavailable_and_not_waiting() {
    let confirming = machine(
        "proving-confirmed-unfetched",
        Fake::by_path(vec![
            (
                "/intended",
                Answer::reply(200, catalogue(u64::from(u32::MAX))),
            ),
            ("/custom_formats", Answer::reply(200, curator(1_700))),
        ]),
    );
    for curator in crate::test_support::curators::ALL {
        written(&confirming, curator.plugin).await;
    }
    assert!(states(&read(&confirming).await)
        .iter()
        .all(|state| *state == SyncState::InSync));
    let unfetched = confirming.with_http(Fake::by_path(vec![
        ("/intended", Answer::reply(200, NOT_FETCHED)),
        ("/custom_formats", Answer::reply(200, curator(1_700))),
    ]));

    let synced = read(&unfetched).await;

    assert!(!synced.is_empty());
    assert!(states(&synced)
        .iter()
        .all(|state| *state == SyncState::SourceUnavailable));
}

#[tokio::test]
async fn a_divergence_after_a_confirmed_read_back_is_a_conflict() {
    let confirming = machine(
        "proving-conflict",
        Fake::by_path(vec![
            ("/intended", Answer::reply(200, catalogue(100))),
            ("/custom_formats", Answer::reply(200, curator(1_700))),
        ]),
    );
    assert!(states(&read(&confirming).await)
        .iter()
        .all(|state| *state == SyncState::InSync));
    let diverged = confirming.with_http(Fake::by_path(vec![
        ("/intended", Answer::reply(200, catalogue(100))),
        ("/custom_formats", Answer::reply(200, curator(50))),
    ]));

    let synced = read(&diverged).await;

    assert!(!synced.is_empty());
    assert!(states(&synced)
        .iter()
        .all(|state| *state == SyncState::Conflict));
}

/// Keep that the sync's last run started at `started` and exited with `exit`.
fn ended(ctx: &Ctx, started: u64, exit: i32) {
    let run = crate::scheduled::kept::ScheduledRun {
        started: crate::instant::Instant::from_seconds(started),
        ended: crate::instant::Instant::from_seconds(started + 1),
        exit: Some(exit),
        log: Vec::new(),
    };
    let kept = crate::scheduled::kept::Kept {
        last: Some(run),
        ..crate::scheduled::kept::Kept::default()
    };
    let records = crate::app::scheduled::records(ctx).unwrap_or_default();
    assert!(crate::scheduled::kept::write(&records, "sync", &kept).is_ok());
}

#[tokio::test]
async fn a_divergence_a_failed_run_left_says_so_and_blames_nothing_else() {
    let confirming = machine(
        "proving-failed-run",
        Fake::by_path(vec![
            ("/intended", Answer::reply(200, catalogue(100))),
            ("/custom_formats", Answer::reply(200, curator(1_700))),
        ]),
    );
    ended(&confirming, 200, 1);
    assert!(states(&read(&confirming).await)
        .iter()
        .all(|state| *state == SyncState::InSync));
    let diverged = confirming.with_http(Fake::by_path(vec![
        ("/intended", Answer::reply(200, catalogue(100))),
        ("/custom_formats", Answer::reply(200, curator(50))),
    ]));

    for (started, exit, standing) in [
        (200, 1, SyncState::Failed),
        (50, 1, SyncState::Conflict),
        (200, 0, SyncState::Conflict),
    ] {
        ended(&diverged, started, exit);
        let synced = read(&diverged).await;

        assert!(!synced.is_empty());
        for one in synced {
            let why = one.proof.why.unwrap_or_default();
            assert_eq!(one.state, standing);
            assert_eq!(
                why.contains("something else"),
                standing == SyncState::Conflict
            );
            assert_eq!(
                why.contains("lemonfiber doctor"),
                standing == SyncState::Failed
            );
        }
    }
}

#[tokio::test]
async fn a_write_a_failed_run_took_up_with_no_catalogue_is_a_failure_and_not_waiting() {
    let ctx = machine(
        "proving-failed-unfetched",
        Fake::by_path(vec![
            (
                "/intended",
                Answer::reply(200, r#"{"catalogue":"unreadable","why":"no clone"}"#),
            ),
            ("/custom_formats", Answer::reply(200, curator(50))),
        ]),
    );
    for curator in crate::test_support::curators::ALL {
        written(&ctx, curator.plugin).await;
    }
    for (started, standing) in [
        (ctx.seconds() + 1, SyncState::Failed),
        (1, SyncState::Waiting),
    ] {
        ended(&ctx, started, 1);
        let synced = read(&ctx).await;

        assert!(!synced.is_empty());
        assert!(states(&synced).iter().all(|state| *state == standing));
    }
}

#[tokio::test]
async fn a_secret_store_that_cannot_be_read_shows_no_word_of_the_sync() {
    let http = Fake::by_path(vec![
        (
            "/intended",
            Answer::reply(200, r#"{"catalogue":"unreadable","why":"the-key-held"}"#),
        ),
        ("/custom_formats", Answer::reply(200, curator(1_700))),
    ]);
    let ctx = machine("proving-unmasked", Arc::clone(&http));
    let _ = std::fs::write(
        crate::settings::secrets_at(&ctx).unwrap_or_default(),
        "not a store",
    );

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced
        .iter()
        .all(|one| one.state == SyncState::Unconfigured));
    let said = serde_json::to_string(&synced).unwrap_or_default();
    assert!(!said.contains("the-key-held"), "{said}");
    assert!(!http.asked_for("/intended"));
}

#[tokio::test]
async fn a_write_landing_while_curators_are_read_is_kept_beside_the_confirmation() {
    let inner = Fake::by_path(vec![
        ("/intended", Answer::reply(200, catalogue(100))),
        ("/custom_formats", Answer::reply(200, curator(1_700))),
    ]);
    let landing: Arc<std::sync::Mutex<Option<std::path::PathBuf>>> = Arc::default();
    let at = Arc::clone(&landing);
    let http = Fake::handing(move |request| {
        if request.url.contains("custom_formats") {
            if let Some(path) = at.lock().ok().and_then(|held| held.clone()) {
                let _ = std::fs::write(
                    path,
                    r#"{"elsewhere":{"written":5,"confirmed":null,"previewed":null}}"#,
                );
            }
        }
        let inner = Arc::clone(&inner);
        Box::pin(async move { crate::ports::http::Http::send(&*inner, &request).await })
    });
    let ctx = machine("proving-landing", http);
    let record = crate::app::targets::beside_env(&ctx, crate::config::paths::QUALITY_SYNC);
    if let Ok(mut held) = landing.lock() {
        held.clone_from(&record);
    }

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    let kept = record
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    assert!(kept.contains(r#""elsewhere":{"written":5"#), "{kept}");
    assert!(
        kept.contains(r#""sonarr":{"written":null,"confirmed":"#),
        "{kept}"
    );
}

/// An unsupported operation, as an adapter refuses one.
fn unsupported() -> Answer {
    Answer::served(
        500,
        crate::ports::http::PROBLEM,
        r#"{"type": "unsupported", "detail": "not this release"}"#,
    )
}

/// Where the sync stands with every curator, the sync answering `intended` and the curators
/// `custom_formats` as given.
async fn standing(name: &str, intended: Answer, custom_formats: Answer) -> Vec<QualitySync> {
    let http = Fake::by_path(vec![
        ("/intended", intended),
        ("/custom_formats", custom_formats),
    ]);
    read(&machine(name, http)).await
}

#[tokio::test]
async fn an_answer_neither_side_can_give_is_told_apart_from_one_that_failed() {
    for (name, intended, custom_formats, expected) in [
        (
            "proving-sync-unsupported",
            unsupported(),
            Answer::reply(200, curator(1_700)),
            SyncState::Unconfigured,
        ),
        (
            "proving-sync-failed",
            Answer::reply(500, "down"),
            Answer::reply(200, curator(1_700)),
            SyncState::SourceUnavailable,
        ),
        (
            "proving-curator-unsupported",
            Answer::reply(200, catalogue(100)),
            unsupported(),
            SyncState::Unconfigured,
        ),
        (
            "proving-curator-failed",
            Answer::reply(200, catalogue(100)),
            Answer::reply(500, "down"),
            SyncState::Unreached,
        ),
        (
            "proving-curator-refused",
            Answer::reply(200, catalogue(100)),
            Answer::reply(401, "no"),
            SyncState::Unreached,
        ),
    ] {
        let synced = standing(name, intended, custom_formats).await;
        assert!(!synced.is_empty(), "{name}");
        assert!(
            synced.iter().all(|one| one.state == expected
                && one.proof.state == ProofState::Unknown
                && one.proof.why.is_some()),
            "{name}: {synced:?}"
        );
    }
}

#[tokio::test]
async fn a_curator_not_yet_askable_or_holding_no_key_is_unconfigured() {
    let http = Fake::by_path(vec![
        ("/intended", Answer::reply(200, catalogue(100))),
        ("/custom_formats", Answer::reply(200, curator(1_700))),
    ]);
    let unasked =
        crate::test_support::syncing::machine("proving-unasked", Arc::clone(&http), false);
    let keyless = machine("proving-keyless", http);
    for curator in crate::test_support::curators::ALL {
        if let Some(installed) = curator.installed() {
            crate::settings::forgotten(&keyless, &installed);
        }
    }

    for (ctx, why) in [
        (&unasked, "cannot be asked yet"),
        (&keyless, "holds no key"),
    ] {
        let synced = read(ctx).await;
        assert!(!synced.is_empty());
        assert!(
            synced.iter().all(|one| one.state == SyncState::Unconfigured
                && one
                    .proof
                    .why
                    .as_deref()
                    .is_some_and(|said| said.contains(why))),
            "{synced:?}"
        );
    }
}

#[tokio::test]
async fn a_write_a_sync_that_never_ran_has_not_taken_up_says_so() {
    let never_ran = catalogue(0).replace(r#""ran":0"#, r#""ran":null"#);
    let ctx = machine(
        "proving-never-ran",
        Fake::by_path(vec![
            ("/intended", Answer::reply(200, never_ran)),
            ("/custom_formats", Answer::reply(200, curator(50))),
        ]),
    );
    for curator in crate::test_support::curators::ALL {
        written(&ctx, curator.plugin).await;
    }

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced.iter().all(|one| one.state == SyncState::Waiting
        && one.proof.why.as_deref() == Some("the quality sync has not run against it yet")));
}

#[tokio::test]
async fn pruning_switched_on_lists_the_format_the_preset_does_not_name() {
    let ctx = machine(
        "proving-pruning",
        Fake::by_path(vec![
            ("/intended", Answer::reply(200, catalogue(100))),
            ("/custom_formats", Answer::reply(200, curator(1_700))),
        ]),
    );
    let settings = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::SETTINGS))
        .unwrap_or_default();
    assert!(crate::settings::store::recorded(
        &settings,
        &[(crate::settings::own::QUALITY_PRUNE, Some("on"))].into()
    )
    .is_ok());

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced
        .iter()
        .all(|one| one.diff.formats_removed == vec!["Mine".to_owned()]));
}

#[tokio::test]
async fn a_rehearsal_or_a_record_whose_hold_cannot_be_taken_keeps_nothing() {
    let answering = || {
        Fake::by_path(vec![
            ("/intended", Answer::reply(200, catalogue(100))),
            ("/custom_formats", Answer::reply(200, curator(1_700))),
        ])
    };
    let rehearsing = machine_rehearsing("proving-rehearsing", answering(), true);
    let unheld = machine("proving-unheld", answering());
    let record = |ctx: &Ctx| {
        crate::app::targets::beside_env(ctx, crate::config::paths::QUALITY_SYNC).unwrap_or_default()
    };
    let _ = std::fs::create_dir_all(crate::config::held::beside(&record(&unheld)));

    for ctx in [&rehearsing, &unheld] {
        written(ctx, "sonarr").await;
        assert!(!read(ctx).await.is_empty());
        assert!(!record(ctx).exists());
    }
}

#[tokio::test]
async fn a_sync_not_yet_askable_leaves_every_curator_it_holds_unconfigured() {
    let mut ctx = machine(
        "proving-sync-unasked",
        Fake::by_path(vec![(
            "/custom_formats",
            Answer::reply(200, curator(1_700)),
        )]),
    );
    ctx.seams.engine = Arc::new(crate::test_support::adapted::running(
        &crate::test_support::curators::ALL,
    ));

    let synced = read(&ctx).await;

    assert!(!synced.is_empty());
    assert!(
        synced.iter().all(|one| one.state == SyncState::Unconfigured
            && one
                .proof
                .why
                .as_deref()
                .is_some_and(|said| said.ends_with("cannot be asked yet"))),
        "{synced:?}"
    );
}

#[tokio::test]
async fn a_rehearsal_with_no_environment_file_keeps_no_preview() {
    let mut ctx = machine_rehearsing("proving-nowhere", Fake::by_path(Vec::new()), true);
    let record = crate::app::targets::beside_env(&ctx, crate::config::paths::QUALITY_SYNC)
        .unwrap_or_default();
    ctx.settings.env_file = None;

    previewed(&ctx, "sonarr").await;

    assert!(!record.as_os_str().is_empty());
    assert!(!record.exists());
}
