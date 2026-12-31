use super::{diff, differences, missed, state, Kept};
use crate::instant::Instant;
use crate::model::{ScoreChange, SyncDiff, SyncState};
use crate::ports::service::{
    CustomFormat, FormatScore, Intended, IntendedProfile, Scored, ScoredProfile,
};

/// One score, of `format`.
fn scored(format: &str, score: i32) -> FormatScore {
    FormatScore {
        format: format.to_owned(),
        score,
    }
}

/// What the catalogue gives: two formats, one profile scoring both.
fn intended() -> Intended {
    Intended {
        formats: vec!["WEB Tier 01".to_owned(), "BR-DISK".to_owned()],
        profiles: vec![IntendedProfile {
            name: "WEB-1080p".to_owned(),
            minimum: 0,
            cutoff: 10_000,
            scores: vec![scored("WEB Tier 01", 1_700), scored("BR-DISK", -10_000)],
        }],
        ran: Some(Instant::from_seconds(100)),
    }
}

/// A curator holding `formats`, and the profile scoring them as `scores`.
fn held(formats: &[&str], scores: Vec<FormatScore>) -> Scored {
    Scored {
        formats: formats
            .iter()
            .zip(1..)
            .map(|(name, id)| CustomFormat {
                id,
                name: (*name).to_owned(),
            })
            .collect(),
        profiles: vec![ScoredProfile {
            id: 7,
            name: "WEB-1080p".to_owned(),
            minimum: 0,
            cutoff: 10_000,
            scores,
        }],
    }
}

/// A curator holding exactly what the catalogue gives.
fn matching() -> Scored {
    held(
        &["WEB Tier 01", "BR-DISK"],
        vec![scored("WEB Tier 01", 1_700), scored("BR-DISK", -10_000)],
    )
}

#[test]
fn a_curator_holding_what_the_catalogue_gives_has_no_diff_and_no_difference() {
    assert_eq!(diff(&matching(), &intended(), true), SyncDiff::default());
    assert!(differences(&matching(), &intended()).is_empty());
}

#[test]
fn a_missing_format_is_created_and_a_drifted_score_changed_from_what_is_held() {
    let curator = held(&["WEB Tier 01"], vec![scored("WEB Tier 01", 50)]);
    let found = diff(&curator, &intended(), false);
    assert_eq!(found.formats_created, vec!["BR-DISK".to_owned()]);
    assert_eq!(
        found.scores_changed,
        vec![
            ScoreChange {
                profile: "WEB-1080p".to_owned(),
                format: "WEB Tier 01".to_owned(),
                from: Some(50),
                to: 1_700,
            },
            ScoreChange {
                profile: "WEB-1080p".to_owned(),
                format: "BR-DISK".to_owned(),
                from: None,
                to: -10_000,
            },
        ]
    );
}

#[test]
fn a_format_the_preset_does_not_name_is_removed_only_while_pruning_is_on() {
    let curator = held(
        &["WEB Tier 01", "BR-DISK", "Mine"],
        vec![scored("WEB Tier 01", 1_700), scored("BR-DISK", -10_000)],
    );
    assert!(diff(&curator, &intended(), false)
        .formats_removed
        .is_empty());
    assert_eq!(
        diff(&curator, &intended(), true).formats_removed,
        vec!["Mine".to_owned()]
    );
}

#[test]
fn a_missing_profile_is_created_rather_than_scored() {
    let mut curator = matching();
    curator.profiles.clear();
    let found = diff(&curator, &intended(), false);
    assert_eq!(found.profiles_created, vec!["WEB-1080p".to_owned()]);
    assert!(found.scores_changed.is_empty());
}

#[test]
fn each_difference_names_what_was_expected_and_what_was_read() {
    let mut curator = held(&["WEB Tier 01"], vec![scored("WEB Tier 01", 50)]);
    for profile in &mut curator.profiles {
        profile.cutoff = 9_000;
    }
    assert_eq!(
        differences(&curator, &intended()),
        vec![
            "the custom format BR-DISK is absent".to_owned(),
            "WEB-1080p has a cutoff score of 9000 where 10000 was expected".to_owned(),
            "WEB-1080p gives WEB Tier 01 50 where 1700 was expected".to_owned(),
            "WEB-1080p scores the custom format BR-DISK, which the curator lacks".to_owned(),
        ]
    );
}

#[test]
fn a_matching_read_back_is_in_sync_once_the_sync_ran_after_the_last_write() {
    let kept = Kept {
        written: Some(200),
        confirmed: None,
        previewed: None,
    };
    assert_eq!(state(false, kept, Some(200), None), SyncState::InSync);
    assert_eq!(state(false, Kept::default(), None, None), SyncState::InSync);
}

#[test]
fn a_write_the_sync_has_not_run_since_is_waiting_whatever_the_curator_holds() {
    let kept = Kept {
        written: Some(200),
        ..Kept::default()
    };
    for differs in [true, false] {
        assert_eq!(state(differs, kept, Some(100), None), SyncState::Waiting);
        assert_eq!(state(differs, kept, None, None), SyncState::Waiting);
    }
}

#[test]
fn a_write_the_sync_ran_after_that_still_differs_failed() {
    let kept = Kept {
        written: Some(200),
        ..Kept::default()
    };
    assert_eq!(state(true, kept, Some(300), None), SyncState::Failed);
}

#[test]
fn a_divergence_after_a_confirmation_with_no_write_since_is_a_conflict() {
    let kept = Kept {
        written: Some(200),
        confirmed: Some(400),
        previewed: None,
    };
    assert_eq!(state(true, kept, Some(300), None), SyncState::Conflict);
    let never_written = Kept {
        confirmed: Some(400),
        ..Kept::default()
    };
    assert_eq!(
        state(true, never_written, Some(300), None),
        SyncState::Conflict
    );
}

#[test]
fn a_divergence_a_failed_run_left_is_a_failure_and_no_conflict() {
    let confirmed = Kept {
        written: Some(200),
        confirmed: Some(400),
        previewed: None,
    };
    let written = Kept {
        written: Some(200),
        ..Kept::default()
    };
    for kept in [confirmed, written, Kept::default()] {
        for ran in [Some(100), Some(300), None] {
            assert_eq!(state(true, kept, ran, Some(500)), SyncState::Failed);
        }
    }
    assert_eq!(
        state(false, confirmed, Some(300), Some(500)),
        SyncState::InSync
    );
    assert_eq!(
        state(true, written, Some(100), Some(150)),
        SyncState::Waiting
    );
}

#[test]
fn a_run_that_failed_for_another_curator_missed_only_that_one() {
    assert_eq!(missed(Some(500), Some(300)), Some(500));
    assert_eq!(missed(Some(500), None), Some(500));
    assert_eq!(missed(Some(500), Some(510)), None);
    assert_eq!(missed(None, Some(300)), None);
}

#[test]
fn a_divergence_nothing_wrote_or_rehearsed_is_drift_and_a_rehearsed_one_previewed() {
    assert_eq!(
        state(true, Kept::default(), Some(300), None),
        SyncState::Drift
    );
    let previewed = Kept {
        previewed: Some(300),
        ..Kept::default()
    };
    assert_eq!(
        state(true, previewed, Some(300), None),
        SyncState::Previewed
    );
}

#[test]
fn an_absent_profile_and_a_format_held_but_unscored_are_each_named() {
    let mut curator = matching();
    curator.profiles.clear();
    assert_eq!(
        differences(&curator, &intended()),
        vec!["the quality profile WEB-1080p is absent".to_owned()]
    );
    let unscored = held(
        &["WEB Tier 01", "BR-DISK"],
        vec![scored("WEB Tier 01", 1_700)],
    );
    assert_eq!(
        differences(&unscored, &intended()),
        vec!["WEB-1080p gives BR-DISK no score where -10000 was expected".to_owned()]
    );
}

#[test]
fn a_profile_whose_minimum_or_cutoff_drifted_has_each_changed_from_what_is_held() {
    let mut curator = matching();
    for profile in &mut curator.profiles {
        profile.minimum = 100;
        profile.cutoff = 2_000;
    }
    let found = diff(&curator, &intended(), false);
    assert_eq!(
        found.limits_changed,
        vec![
            crate::model::LimitChange {
                profile: "WEB-1080p".to_owned(),
                limit: crate::model::ProfileLimit::Minimum,
                from: 100,
                to: 0,
            },
            crate::model::LimitChange {
                profile: "WEB-1080p".to_owned(),
                limit: crate::model::ProfileLimit::Cutoff,
                from: 2_000,
                to: 10_000,
            },
        ]
    );
    assert!(!found.is_empty());
}
