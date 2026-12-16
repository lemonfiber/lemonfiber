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
