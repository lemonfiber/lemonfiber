use lemonfiber_core::model::{Automation, AutomationKind, AutomationsReport, Proof, ProofState};

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::StuckReport;

use super::{automations, beside};
use crate::render::news::moment;

/// An automation of `kind` run by `name`, its proof `state`, checked at `checked`.
fn one(kind: AutomationKind, name: &str, state: ProofState, checked: Option<u64>) -> Automation {
    Automation {
        kind,
        name: name.to_owned(),
        proof: Proof {
            state,
            checked,
            against: "sonarr's custom formats and scores".to_owned(),
            why: (state != ProofState::Working).then(|| "nothing read the scores back".to_owned()),
        },
    }
}

#[test]
fn a_stack_running_no_automation_says_so() {
    assert_eq!(
        automations(&AutomationsReport::default()).text(),
        "This stack runs no automation beside its services."
    );
}

#[test]
fn each_automation_is_said_with_its_proof_when_it_was_checked_and_why() {
    let said = automations(&AutomationsReport {
        automations: vec![
            one(
                AutomationKind::QualitySync,
                "recyclarr",
                ProofState::Working,
                Some(1_795_563_600),
            ),
            one(
                AutomationKind::CrossSeed,
                "cross-seed",
                ProofState::Unproven,
                None,
            ),
            one(
                AutomationKind::Announce,
                "autobrr",
                ProofState::Unknown,
                None,
            ),
            one(
                AutomationKind::Cleanup,
                "maintainerr",
                ProofState::Unproven,
                None,
            ),
            one(
                AutomationKind::PlaybackStats,
                "tautulli",
                ProofState::Unproven,
                None,
            ),
            one(
                AutomationKind::Metrics,
                "prometheus",
                ProofState::Unproven,
                None,
            ),
        ],
    })
    .text();
    for expected in [
        "Quality-profile sync by recyclarr: working, against sonarr's custom formats and scores"
            .to_owned(),
        format!("  last checked {}", moment(1_795_563_600)),
        "Cross-seeding by cross-seed: not proved yet".to_owned(),
        "  never checked yet".to_owned(),
        "  nothing read the scores back".to_owned(),
        "Announce grabbing by autobrr: cannot be told".to_owned(),
        "Library cleanup by maintainerr".to_owned(),
        "Playback statistics by tautulli".to_owned(),
        "Metrics by prometheus".to_owned(),
    ] {
        assert!(said.contains(&expected), "{expected} in {said}");
    }
}

#[test]
fn what_runs_beside_the_stack_is_said_and_nothing_else_is() {
    assert_eq!(
        beside(&Outcome::Automations(AutomationsReport::default())).text(),
        automations(&AutomationsReport::default()).text()
    );
    assert!(beside(&Outcome::Stuck(StuckReport::default()))
        .text()
        .is_empty());
}

/// Playback statistics run here, the recorder unhosted, the media server silent.
fn playback(state: lemonfiber_core::model::PlaybackState) -> Outcome {
    Outcome::PlaybackStats(statistics(state))
}

/// The statistics [`playback`] answers with.
fn statistics(
    state: lemonfiber_core::model::PlaybackState,
) -> lemonfiber_core::model::PlaybackStatsReport {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{
        PlaybackBackfill, PlaybackDay, PlaybackReporting, PlaybackStatsReport,
    };
    PlaybackStatsReport {
        state,
        proof: one(
            AutomationKind::PlaybackStats,
            "jellyfin",
            ProofState::Working,
            Some(1),
        )
        .proof,
        hosted: false,
        last_heard: None,
        backfill: PlaybackBackfill {
            reporting: PlaybackReporting::NotKept,
            horizon: Some(Instant::from_seconds(0)),
            reached: None,
            done: true,
            asked: false,
        },
        keep_days: 365,
        days: vec![PlaybackDay {
            day: "2026-12-15".to_owned(),
            plays: 2,
            seconds: 5_400,
        }],
        stale: true,
        history_unread: Some("the settings could not be read".to_owned()),
        forgetting: None,
        deleted: None,
        deletion: None,
        rehearsed: false,
    }
}

#[test]
fn playback_statistics_say_what_keeps_them_from_being_whole_and_each_day_naming_nobody() {
    use lemonfiber_core::model::PlaybackState;
    let said = beside(&playback(PlaybackState::Degraded)).text();
    for line in [
        "Playback statistics are degraded.",
        "The recorder is not hosted",
        "these figures are the last known",
        "keeps no playback reporting",
        "Days kept: 365.",
        "2026-12-15: 2 plays, 1h 30m",
    ] {
        assert!(said.contains(line), "{said}");
    }
    assert_eq!(
        beside(&playback(PlaybackState::Unconfigured)).text(),
        "Playback statistics are not run: no media server in this stack declares playback \
         reporting."
    );
}

#[test]
fn playback_statistics_say_each_state_where_the_backfill_came_to_and_that_a_rehearsal_kept_nothing()
{
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{PlaybackReporting, PlaybackState, PlaybackStatsReport};
    for (state, said) in [
        (PlaybackState::Verifying, "being verified."),
        (PlaybackState::Ingesting, "recording."),
        (PlaybackState::Backfilled, "recording, backfilled."),
        (
            PlaybackState::ForwardOnly,
            "recording from the recorder's first wake on.",
        ),
    ] {
        let text = beside(&playback(state)).text();
        assert!(
            text.contains(&format!("Playback statistics are {said}")),
            "{text}"
        );
    }
    let said = |change: fn(&mut PlaybackStatsReport)| {
        let mut report = statistics(PlaybackState::Ingesting);
        change(&mut report);
        beside(&Outcome::PlaybackStats(report)).text()
    };
    for (change, line) in [
        (
            (|report: &mut PlaybackStatsReport| report.rehearsed = true)
                as fn(&mut PlaybackStatsReport),
            "Rehearsal: nothing was asked of the recorder or kept.",
        ),
        (
            |report| report.last_heard = Some(Instant::from_seconds(0)),
            "A session was last heard ",
        ),
        (
            |report| report.deleted = Some(Instant::from_seconds(0)),
            "The viewing history was last deleted ",
        ),
        (
            |report| report.deletion = Some(lemonfiber_core::model::HistoryDeletion::CutOff),
            "That deletion was cut off",
        ),
        (
            |report| report.backfill.reporting = PlaybackReporting::Kept,
            "The backfill has reached the newest play the media server reports.",
        ),
        (
            |report| {
                report.backfill.reporting = PlaybackReporting::Kept;
                report.backfill.done = false;
            },
            "The backfill has not taken a page yet.",
        ),
        (
            |report| {
                report.backfill.reporting = PlaybackReporting::Kept;
                report.backfill.done = false;
                report.backfill.reached = Some(Instant::from_seconds(0));
            },
            "The backfill has come to ",
        ),
        (
            |report| report.backfill.reporting = PlaybackReporting::Unasked,
            "The media server has not been asked for its playback reporting yet.",
        ),
        (
            |report| report.backfill.asked = true,
            "A backfill is asked for at the recorder's next wake.",
        ),
    ] {
        let text = said(change);
        assert!(text.contains(line), "{line}: {text}");
    }
}

#[test]
fn deleting_the_history_says_what_goes_what_stays_and_from_when_cleanup_can_judge_again() {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{Forgetting, HistoryForgetting, PlaybackState};
    let from = Some(Instant::from_seconds(0));
    for (state, cleanup_from, line) in [
        (
            Forgetting::Unconfirmed,
            None,
            "Plays kept under a member: 3. Nothing was deleted. Deleting them cannot be undone",
        ),
        (
            Forgetting::Done,
            from,
            "Deleted for good, plays kept under a member: 3.",
        ),
        (
            Forgetting::Unconfirmed,
            from,
            "Once they are gone, library cleanup draws no plan before ",
        ),
        (
            Forgetting::Unconfirmed,
            None,
            "were last played: 2. That would go too; the title, its path and the rule that chose it stay",
        ),
        (
            Forgetting::Done,
            None,
            "were last played: 2. That went too; the title, its path and the rule that chose it stay",
        ),
    ] {
        let mut report = statistics(PlaybackState::Ingesting);
        report.forgetting = Some(HistoryForgetting {
            state,
            plays: 3,
            cleaned: 2,
            cleanup_from,
        });
        let text = beside(&Outcome::PlaybackStats(report)).text();
        assert!(text.contains(line), "{line}: {text}");
    }
}

/// The metrics pipeline partial: one exporter up missing a series and dropping some, one
/// down saying why, one service unmonitored, the scraper unhosted.
fn metering(state: lemonfiber_core::model::MetricsState) -> lemonfiber_core::model::MetricsReport {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{
        MetricsDashboardStanding, MetricsRenderer, MetricsReport, MetricsTarget, Proof, ProofState,
        TargetState,
    };
    let target = |service: &str, state| MetricsTarget {
        service: service.to_owned(),
        state,
        last_scrape: Some(Instant::from_seconds(0)),
        why: None,
        missing: Vec::new(),
        dropped: 0,
    };
    MetricsReport {
        state,
        proof: Proof {
            state: ProofState::Unproven,
            checked: Some(0),
            against: "the metrics store".to_owned(),
            why: Some("radarr-exporter did not answer its last scrape".to_owned()),
        },
        hosted: false,
        targets: vec![
            MetricsTarget {
                why: Some("its exporter answered 500".to_owned()),
                ..target("radarr-exporter", TargetState::Down)
            },
            MetricsTarget {
                last_scrape: None,
                ..target("plain-down", TargetState::Down)
            },
            MetricsTarget {
                missing: vec!["sonarr_gone".to_owned(), "sonarr_lost".to_owned()],
                dropped: 3,
                ..target("sonarr-exporter", TargetState::Up)
            },
            MetricsTarget {
                last_scrape: None,
                ..target("sonarr", TargetState::Unmonitored)
            },
        ],
        dashboards: vec![MetricsDashboardStanding {
            name: "sonarr-exporter".to_owned(),
            title: "sonarr-exporter".to_owned(),
            empty: vec!["sonarr_gone".to_owned(), "sonarr_lost".to_owned()],
            drifted: true,
            address: Some("https://den.local:8443/metrics/sonarr-exporter".to_owned()),
        }],
        renderer: Some(MetricsRenderer {
            service: "grafana".to_owned(),
            drifted: vec!["saved".to_owned()],
        }),
        keep_days: 30,
        bytes: 2_048,
        projected_bytes: 61_440,
        rehearsed: false,
        unaddressed: None,
    }
}

#[test]
fn the_metrics_pipeline_says_each_target_what_is_missing_and_what_to_do() {
    use lemonfiber_core::model::MetricsState;
    let said = beside(&Outcome::Metrics(metering(MetricsState::Partial))).text();
    for line in [
        "Metrics are partial.",
        "The scraper is not hosted, so nothing is scraped: run `lemonfiber hosting install metrics`.",
        &format!("  radarr-exporter: down, last scraped {}", moment(0)),
        "    its exporter answered 500",
        "`lemonfiber logs radarr-exporter`",
        "  plain-down: down, never scraped",
        &format!("  sonarr-exporter: up, last scraped {}", moment(0)),
        "    missing sonarr_gone, sonarr_lost:",
        "    3 series past the most a target keeps were dropped today",
        "  sonarr: unmonitored, it declares no exporter",
        "Its proof: not proved yet, against the metrics store",
        "  radarr-exporter did not answer its last scrape",
        "  dashboard sonarr-exporter: sonarr-exporter",
        "    drawing nothing: sonarr_gone, sonarr_lost",
        "    changed by hand, and kept as it is: `lemonfiber metrics regenerate` writes it again",
        "    opens at https://den.local:8443/metrics/sonarr-exporter",
        "  grafana draws the dashboards",
        "    holding saved not as generated: `lemonfiber metrics regenerate` hands them to it again",
        "The store holds 2.0 KiB, and 60.0 KiB over the 30 days kept",
    ] {
        assert!(said.contains(line), "{line} in {said}");
    }
    let unaddressed = lemonfiber_core::model::MetricsReport {
        unaddressed: Some("Nothing has served the web interface yet.".to_owned()),
        ..metering(MetricsState::Partial)
    };
    assert!(beside(&Outcome::Metrics(unaddressed))
        .text()
        .contains("  Nothing has served the web interface yet."));
    assert_eq!(
        beside(&Outcome::Metrics(metering(MetricsState::Unconfigured))).text(),
        "Metrics are not scraped: no service in this stack declares an exporter."
    );
}

#[test]
fn the_metrics_pipeline_says_each_state_and_that_a_rehearsal_kept_nothing() {
    use lemonfiber_core::model::MetricsState;
    for (state, said) in [
        (MetricsState::Healthy, "Metrics are healthy."),
        (
            MetricsState::Stale,
            "Metrics are stale: no sample is newer than two scrape intervals.",
        ),
        (MetricsState::UnconfiguredStore, "cannot be written"),
    ] {
        let text = beside(&Outcome::Metrics(metering(state))).text();
        assert!(text.contains(said), "{said} in {text}");
    }
    let mut hosted = metering(MetricsState::Healthy);
    hosted.hosted = true;
    hosted.rehearsed = true;
    let text = beside(&Outcome::Metrics(hosted)).text();
    assert!(
        text.starts_with("Rehearsal: nothing was scraped or kept."),
        "{text}"
    );
    assert!(!text.contains("not hosted"), "{text}");
    let mut unrendered = metering(MetricsState::Healthy);
    unrendered.renderer = None;
    let text = beside(&Outcome::Metrics(unrendered)).text();
    assert!(
        text.contains("No renderer draws the dashboards: install one that renders metrics."),
        "{text}"
    );
}

#[test]
fn a_dashboard_drawn_says_each_panels_latest_value_or_why_it_draws_nothing() {
    use lemonfiber_core::model::{MetricsDashboard, MetricsPanel, MetricsPoint, MetricsSeries};
    let drawn = MetricsDashboard {
        name: "stack".to_owned(),
        title: "Stack".to_owned(),
        range: 3_600,
        step: 8,
        panels: vec![
            MetricsPanel {
                title: "up".to_owned(),
                query: "up".to_owned(),
                series: vec![MetricsSeries {
                    labels: [("job".to_owned(), "sonarr-exporter".to_owned())].into(),
                    points: vec![
                        MetricsPoint { at: 0, value: 0.0 },
                        MetricsPoint { at: 8, value: 1.0 },
                    ],
                }],
                why: None,
            },
            MetricsPanel {
                title: "gone".to_owned(),
                query: "gone".to_owned(),
                series: Vec::new(),
                why: None,
            },
            MetricsPanel {
                title: "slow".to_owned(),
                query: "slow".to_owned(),
                series: Vec::new(),
                why: Some("query timed out".to_owned()),
            },
        ],
    };
    let said = beside(&Outcome::MetricsDashboard(Box::new(drawn))).text();
    for line in [
        "Stack over the last 3600 seconds, a point every 8 seconds.",
        "  up: up",
        &format!("    {{job=sonarr-exporter}} 1 at {}", moment(8)),
        "  gone: gone\n    draws nothing",
        "  slow: slow\n    query timed out",
    ] {
        assert!(said.contains(line), "{line} in {said}");
    }
}

/// Cleanup held to `state`, its proof working, a plan of a film and two episodes of a
/// series waiting, and an apply that removed one file, kept another and found one gone.
fn cleaning(state: lemonfiber_core::model::CleanupState) -> lemonfiber_core::model::CleanupReport {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::{
        Cleaned, CleanedFile, CleanupApplied, CleanupCandidate, CleanupEvidence, CleanupFile,
        CleanupHeldBack, CleanupPlan, CleanupReport, CleanupRule, CleanupTitle,
    };
    use lemonfiber_core::ports::media::Kind;
    use lemonfiber_core::ports::service::EpisodeNumbers;
    let candidate = |path: &str, episodes: Vec<EpisodeNumbers>| CleanupCandidate {
        episodes,
        file: CleanupFile {
            id: lemonfiber_core::ports::service::CuratorId::from(1),
            path: path.to_owned(),
            size: 2_048,
        },
        rule: CleanupRule::PlayedAndIdle,
        evidence: CleanupEvidence {
            last_played: Instant::from_seconds(0),
            finished: 3,
        },
    };
    let file = |title: &str, came_to: Cleaned, why: Option<&str>| CleanedFile {
        curator: "radarr".to_owned(),
        title: title.to_owned(),
        path: format!("/data/media/{title}.mkv"),
        came_to,
        why: why.map(str::to_owned),
    };
    CleanupReport {
        state,
        proof: one(
            AutomationKind::Cleanup,
            "lemonfiber",
            ProofState::Working,
            Some(1),
        )
        .proof,
        idle_days: 180,
        refused: None,
        plan: Some(CleanupPlan {
            id: "abc123".to_owned(),
            drawn: Instant::from_seconds(0),
            reclaims: 4_096,
            titles: vec![
                CleanupTitle {
                    curator: "radarr".to_owned(),
                    kind: Kind::Movies,
                    id: lemonfiber_core::ports::service::CuratorId::from(7),
                    title: "Sintel".to_owned(),
                    candidates: vec![candidate("/data/media/Sintel.mkv", Vec::new())],
                },
                CleanupTitle {
                    curator: "sonarr".to_owned(),
                    kind: Kind::Tv,
                    id: lemonfiber_core::ports::service::CuratorId::from(8),
                    title: "Night Shift".to_owned(),
                    candidates: vec![candidate(
                        "/data/media/Night Shift - S01E01-E02.mkv",
                        vec![
                            EpisodeNumbers {
                                season: 1,
                                number: 1,
                            },
                            EpisodeNumbers {
                                season: 1,
                                number: 2,
                            },
                        ],
                    )],
                },
            ],
            held_back: vec![CleanupHeldBack {
                titles: ["One", "Two", "Three", "Four", "Five", "Six", "Seven"]
                    .map(str::to_owned)
                    .into(),
                why: "nobody listened".to_owned(),
                from: Instant::from_seconds(0),
            }],
            limit: Some("it leaves no trace".to_owned()),
        }),
        nothing_matches: false,
        applied: Some(CleanupApplied {
            plan: "def456".to_owned(),
            at: Instant::from_seconds(0),
            files: vec![
                file("Elephants Dream", Cleaned::Removed, None),
                file("Big Buck Bunny", Cleaned::Kept, Some("radarr refused")),
                file("Tears of Steel", Cleaned::AlreadyGone, None),
            ],
        }),
        rehearsed: false,
    }
}

#[test]
fn cleanup_says_its_plan_each_candidate_with_its_evidence_and_what_the_last_apply_came_to() {
    use lemonfiber_core::instant::Instant;
    use lemonfiber_core::model::CleanupState;
    let said = beside(&Outcome::Cleanup(Box::new(cleaning(
        CleanupState::AwaitingConfirmation,
    ))))
    .text();
    let when = Instant::from_seconds(0).said();
    for line in [
        "Library cleanup is awaiting confirmation of a plan.".to_owned(),
        "A file nobody has played for 180 days may be chosen.".to_owned(),
        "Plan abc123 reclaims 4.0 KiB; apply it with `lemonfiber cleanup apply abc123`.".to_owned(),
        "  Sintel (radarr):".to_owned(),
        format!(
            "    /data/media/Sintel.mkv (2.0 KiB), played, idle and wanted by nobody: last \
             played {when}, 3 finished plays"
        ),
        "  Night Shift (sonarr):".to_owned(),
        "    S01E01, S01E02 /data/media/Night Shift - S01E01-E02.mkv (2.0 KiB)".to_owned(),
        "Mind: it leaves no trace.".to_owned(),
        "Titles left out of it: 7, because nobody listened: One, Two, Three, Four, Five and \
         2 more, which `lemonfiber cleanup show --json` names."
            .to_owned(),
        format!("The last apply, of plan def456, {when}:"),
        "  removed /data/media/Elephants Dream.mkv of Elephants Dream".to_owned(),
        "  kept /data/media/Big Buck Bunny.mkv of Big Buck Bunny: radarr refused".to_owned(),
        "  already gone /data/media/Tears of Steel.mkv of Tears of Steel".to_owned(),
    ] {
        assert!(said.contains(&line), "{line} in {said}");
    }
    assert!(!said.contains("Rehearsal"), "{said}");
}

#[test]
fn cleanup_says_each_state_a_refusal_that_nothing_matches_and_that_a_rehearsal_kept_nothing() {
    use lemonfiber_core::model::CleanupState;
    for (state, said) in [
        (CleanupState::Idle, "Library cleanup is idle."),
        (
            CleanupState::DryRun,
            "Library cleanup is rehearsing a plan.",
        ),
        (
            CleanupState::Cleaning,
            "Library cleanup is applying a plan.",
        ),
        (
            CleanupState::Degraded,
            "Library cleanup is degraded: what the household watched and asked cannot all be read.",
        ),
        (
            CleanupState::Held,
            "Library cleanup is held: plans are drawn, none applied.",
        ),
    ] {
        let text = beside(&Outcome::Cleanup(Box::new(cleaning(state)))).text();
        assert!(text.contains(said), "{said} in {text}");
    }
    let mut refused = cleaning(CleanupState::Degraded);
    refused.refused = Some("members' history is off".to_owned());
    refused.plan = None;
    refused.nothing_matches = true;
    refused.applied = None;
    refused.rehearsed = true;
    let text = beside(&Outcome::Cleanup(Box::new(refused))).text();
    for line in [
        "Rehearsal: no plan was kept and nothing was removed.",
        "No plan was drawn: members' history is off.",
        "Nothing matches, so there is nothing to clean.",
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }
    let mut emptied = cleaning(CleanupState::Idle);
    for applied in &mut emptied.applied {
        applied.files.clear();
    }
    let plans = emptied.plan.iter_mut();
    for held_back in plans.flat_map(|plan| &mut plan.held_back) {
        held_back.titles.truncate(2);
    }
    let text = beside(&Outcome::Cleanup(Box::new(emptied))).text();
    for line in [
        "the viewing history was deleted while it ran",
        "Titles left out of it: 2, because nobody listened: One, Two.",
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }
    let mut quiet = cleaning(CleanupState::Idle);
    quiet.plan = None;
    quiet.applied = None;
    let text = beside(&Outcome::Cleanup(Box::new(quiet))).text();
    assert!(
        !text.contains("Plan ") && !text.contains("Nothing matches"),
        "{text}"
    );
    assert_eq!(
        beside(&Outcome::Cleanup(Box::new(cleaning(
            CleanupState::Unconfigured
        ))))
        .text(),
        "Library cleanup is not run: this stack records no playback, or no curator files video."
    );
}
