use super::*;
use crate::render::fixtures::*;
use lemonfiber_core::model::{
    Disposition, MusicReport, QualityReport, Triggered, UpgradeMedia, UpgradeReport,
};

#[test]
fn a_preset_choice_warns_only_where_this_machine_would_transcode() {
    assert!(preset_choice(&preset(true))
        .text()
        .contains("transcode this in software"));
    assert!(!preset_choice(&preset(false))
        .text()
        .contains("transcode this in software"));
}

#[test]
fn every_quality_disposition_says_what_became_of_the_choice() {
    for (disposition, customised, expected) in [
        (Disposition::Recorded, false, "Saved."),
        (Disposition::Recorded, true, "quality reapply"),
        (Disposition::Rehearsed, false, "Would save."),
        (Disposition::Pending, false, "Not saved"),
        (Disposition::Unchanged, false, "Already chosen"),
        (Disposition::Reapplied, true, "overwriting your customised"),
        (Disposition::Reapplied, false, "already in step"),
        (
            Disposition::WouldReapply,
            true,
            "Would reapply the preset, overwriting",
        ),
        (Disposition::WouldReapply, false, "already in step"),
        (Disposition::Shown, true, "no longer authoritative"),
        (Disposition::Synced, false, "Synced:"),
        (Disposition::WouldSync, false, "Would sync:"),
    ] {
        let report = QualityReport {
            offer: None,
            proposed: None,
            rehearsed: false,
            choices: vec![preset(false)],
            music: Some(music_pick()),
            customised,
            overwritten: None,
            offered: lemonfiber_core::model::QualityOffered::default(),
            sync: Vec::new(),
            changes: None,
            explained: None,
            disposition,
        };
        let text = quality(&report).text();
        assert!(text.contains(expected), "{disposition:?}: {text}");
    }
    // Shown with an untouched config says nothing extra.
    let plain = QualityReport {
        offer: None,
        proposed: None,
        rehearsed: false,
        choices: vec![preset(false)],
        music: None,
        customised: false,
        overwritten: None,
        offered: lemonfiber_core::model::QualityOffered::default(),
        sync: Vec::new(),
        changes: None,
        explained: None,
        disposition: Disposition::Shown,
    };
    assert!(!quality(&plain).text().contains("authoritative"));
}

/// Consent to an overwrite is consent to something the operator was shown.
#[test]
fn a_reapply_that_replaced_an_edit_shows_which_lines_went() {
    for disposition in [Disposition::Reapplied, Disposition::WouldReapply] {
        let report = QualityReport {
            offer: None,
            proposed: None,
            rehearsed: false,
            choices: vec![preset(false)],
            music: None,
            customised: true,
            overwritten: Some(lemonfiber_core::model::StackEdit {
                path: "config/recyclarr/recyclarr.yml".to_owned(),
                diff: "- # mine\n+ include:\n".to_owned(),
            }),
            disposition,
            offered: lemonfiber_core::model::QualityOffered::default(),
            sync: Vec::new(),
            changes: None,
            explained: None,
        };
        let text = quality(&report).text();
        assert!(text.contains("What went, in config/recyclarr"), "{text}");
        assert!(text.contains("- # mine"), "{text}");
        assert!(text.contains("+ include:"), "{text}");
    }
}

/// And nothing is offered where there is nothing to show, so the sentence and the
/// lines cannot disagree.
#[test]
fn a_reapply_with_nothing_to_replace_shows_no_lines() {
    let report = QualityReport {
        offer: None,
        proposed: None,
        rehearsed: false,
        choices: vec![preset(false)],
        music: None,
        customised: false,
        overwritten: None,
        offered: lemonfiber_core::model::QualityOffered::default(),
        sync: Vec::new(),
        changes: None,
        explained: None,
        disposition: Disposition::Reapplied,
    };
    assert!(!quality(&report).text().contains("What went"));
}

#[test]
fn the_music_choice_reports_what_became_of_applying_it() {
    for (outcome, expected) in [
        (None, "Applied to the music service."),
        (Some(Triggered::Started), "Applied to the music service."),
        (Some(Triggered::NotStarted), "not up yet"),
        (
            Some(Triggered::Failed {
                detail: "refused".to_owned(),
            }),
            "refused the change: refused",
        ),
    ] {
        let report = MusicReport {
            offer: None,
            replaces: None,
            rehearsed: false,
            choice: music_pick(),
            disposition: Disposition::Recorded,
            outcome,
            changes: lemonfiber_core::quality::CHANGES.to_owned(),
        };
        assert!(music(&report).text().contains(expected));
    }
    // A rehearsal stops at "would save" and never claims it applied anything.
    let rehearsed = MusicReport {
        offer: None,
        replaces: None,
        rehearsed: false,
        choice: music_pick(),
        disposition: Disposition::Rehearsed,
        outcome: None,
        changes: lemonfiber_core::quality::CHANGES.to_owned(),
    };
    let text = music(&rehearsed).text();
    assert!(text.contains("Would save."));
    assert!(!text.contains("Applied"));
}

/// Choosing the format on record already says what that changes, and claims no save.
#[test]
fn a_format_on_record_already_is_not_said_to_be_saved() {
    for disposition in [
        Disposition::Rehearsed,
        Disposition::Pending,
        Disposition::Recorded,
    ] {
        let text = music(&MusicReport {
            offer: None,
            replaces: Some(music_pick()),
            rehearsed: false,
            choice: music_pick(),
            disposition,
            outcome: None,
            changes: "nothing on record changes".to_owned(),
        })
        .text();
        assert!(text.contains("nothing on record changes"), "{text}");
        assert!(
            !text.contains("Would save.") && !text.contains("Saved."),
            "{text}"
        );
    }
}

#[test]
fn an_upgrade_states_its_cost_before_it_is_confirmed() {
    let media = vec![UpgradeMedia {
        media_type: "tv".to_owned(),
        preset: "Balanced".to_owned(),
        total: lemonfiber_core::model::Total::Bytes(3_000_000_000),
        outcome: None,
    }];
    let unconfirmed = UpgradeReport {
        rehearsed: false,
        confirmed: false,
        media: media.clone(),
    };
    let text = upgrade(&unconfirmed).text();
    assert!(text.contains("bandwidth-expensive"));
    assert!(text.contains("Nothing has been changed."));
    // Nothing to upgrade is said plainly rather than shown as an empty list.
    let nothing = UpgradeReport {
        rehearsed: false,
        confirmed: false,
        media: Vec::new(),
    };
    assert!(upgrade(&nothing).text().contains("nothing to upgrade"));
}

#[test]
fn a_confirmed_upgrade_reports_each_services_answer() {
    for (outcome, expected) in [
        (Some(Triggered::Started), "re-search started"),
        (Some(Triggered::NotStarted), "not started"),
        (
            Some(Triggered::Failed {
                detail: "boom".to_owned(),
            }),
            "✗ boom",
        ),
    ] {
        let report = UpgradeReport {
            rehearsed: false,
            confirmed: true,
            media: vec![UpgradeMedia {
                media_type: "tv".to_owned(),
                preset: "Balanced".to_owned(),
                total: lemonfiber_core::model::Total::Bytes(3_000_000_000),
                outcome,
            }],
        };
        assert!(upgrade(&report).text().contains(expected));
    }
}

#[test]
fn an_upgrade_states_each_kinds_total_or_why_it_is_not_known() {
    let report = UpgradeReport {
        rehearsed: false,
        confirmed: false,
        media: vec![
            UpgradeMedia {
                media_type: "tv".to_owned(),
                preset: "balanced".to_owned(),
                total: lemonfiber_core::model::Total::Bytes(3 << 30),
                outcome: None,
            },
            UpgradeMedia {
                media_type: "music".to_owned(),
                preset: "lossless".to_owned(),
                total: lemonfiber_core::model::Total::Unknown("it does not say".to_owned()),
                outcome: None,
            },
        ],
    };
    let text = upgrade(&report).text();
    assert!(text.contains("tv: balanced — 3.0 GiB"), "{text}");
    assert!(
        text.contains("music: lossless — not known: it does not say"),
        "{text}"
    );
}

#[test]
fn each_curator_s_sync_is_said_with_why_where_it_is_not_in_step() {
    use lemonfiber_core::model::{Proof, ProofState, QualitySync, SyncDiff, SyncState};
    for (state, expected) in [
        (SyncState::Unconfigured, "cannot be proved"),
        (SyncState::InSync, "in step with the preset, read back"),
        (SyncState::Drift, "drifted from the preset."),
        (SyncState::Previewed, "a rehearsal showed the changes"),
        (SyncState::Waiting, "waiting for the quality sync to run"),
        (SyncState::Failed, "not in step after the quality sync ran"),
        (SyncState::Unreached, "not read back: it could not be read"),
        (SyncState::Conflict, "changed by something else"),
        (
            SyncState::SourceUnavailable,
            "the quality catalogue could not be read",
        ),
    ] {
        let why = (state != SyncState::InSync).then(|| "the reason".to_owned());
        let report = QualityReport {
            sync: vec![QualitySync {
                curator: "Sonarr".to_owned(),
                media_type: "tv".to_owned(),
                state,
                diff: SyncDiff::default(),
                differences: Vec::new(),
                proof: Proof {
                    state: ProofState::Unproven,
                    checked: None,
                    against: "Sonarr".to_owned(),
                    why: why.clone(),
                },
                applied: None,
            }],
            ..QualityReport::default()
        };
        let said = quality(&report).text();
        assert!(said.contains("Sonarr's quality profiles: "), "{said}");
        assert!(said.contains(expected), "{state:?}: {said}");
        assert_eq!(said.contains("the reason"), why.is_some(), "{said}");
    }
}

/// One curator's account, with what a sync did with it.
fn synced(applied: Option<lemonfiber_core::model::SyncApplied>) -> QualityReport {
    use lemonfiber_core::model::{
        LimitChange, ProfileLimit, Proof, ProofState, QualitySync, ScoreChange, SyncDiff, SyncState,
    };
    QualityReport {
        sync: vec![QualitySync {
            curator: "Sonarr".to_owned(),
            media_type: "tv".to_owned(),
            state: SyncState::Waiting,
            diff: SyncDiff {
                formats_created: vec!["WEB Tier 01".to_owned()],
                profiles_created: vec!["WEB-1080p".to_owned()],
                scores_changed: vec![
                    ScoreChange {
                        profile: "WEB-1080p".to_owned(),
                        format: "x265".to_owned(),
                        from: None,
                        to: -10_000,
                    },
                    ScoreChange {
                        profile: "WEB-1080p".to_owned(),
                        format: "WEB Tier 02".to_owned(),
                        from: Some(50),
                        to: 1_650,
                    },
                ],
                limits_changed: vec![
                    LimitChange {
                        profile: "WEB-1080p".to_owned(),
                        limit: ProfileLimit::Minimum,
                        from: 100,
                        to: 0,
                    },
                    LimitChange {
                        profile: "WEB-1080p".to_owned(),
                        limit: ProfileLimit::Cutoff,
                        from: 2_000,
                        to: 10_000,
                    },
                ],
                formats_removed: vec!["Mine".to_owned()],
            },
            differences: Vec::new(),
            proof: Proof {
                state: ProofState::Unproven,
                checked: None,
                against: "Sonarr".to_owned(),
                why: None,
            },
            applied,
        }],
        ..QualityReport::default()
    }
}

#[test]
fn a_sync_lists_each_change_and_what_became_of_it() {
    use lemonfiber_core::model::SyncApplied;
    let said = quality(&synced(None)).text();
    for line in [
        "+ custom format WEB Tier 01",
        "+ quality profile WEB-1080p",
        "~ WEB-1080p gives x265 -10000 (was no score)",
        "~ WEB-1080p gives WEB Tier 02 1650 (was 50)",
        "- custom format Mine",
        "~ WEB-1080p minimum score 0 (was 100)",
        "~ WEB-1080p cutoff score 10000 (was 2000)",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
    for (applied, expected) in [
        (SyncApplied::Written, "Recorded and written"),
        (SyncApplied::Rehearsed, "this was a rehearsal"),
        (SyncApplied::Unchanged, "Nothing to write."),
        (
            SyncApplied::Kept {
                path: "recyclarr.yml".to_owned(),
            },
            "your edit to recyclarr.yml stands",
        ),
        (
            SyncApplied::Refused {
                why: "the reason".to_owned(),
            },
            "Not written: the reason",
        ),
    ] {
        let said = quality(&synced(Some(applied))).text();
        assert!(said.contains(expected), "{expected}: {said}");
    }
}

#[test]
fn an_explained_release_names_each_format_and_where_its_total_stands() {
    use lemonfiber_core::model::{FormatContribution, ScoreExplained, ScoreStanding};
    let explained = |standing, minimum: Option<i32>, cutoff: Option<i32>| ScoreExplained {
        release: "Show.S01E01".to_owned(),
        media_type: "tv".to_owned(),
        curator: Some("Sonarr".to_owned()),
        profile: minimum.map(|_| "WEB-1080p".to_owned()),
        formats: vec![FormatContribution {
            format: "WEB Tier 01".to_owned(),
            score: 1_700,
        }],
        total: 1_700,
        minimum,
        cutoff,
        standing,
        why: (standing == ScoreStanding::Unknown).then(|| "Sonarr did not answer".to_owned()),
    };
    for (one, expected) in [
        (
            explained(ScoreStanding::BelowMinimum, Some(2_000), Some(3_000)),
            "below the minimum of 2000",
        ),
        (
            explained(ScoreStanding::Taken, Some(0), Some(3_000)),
            "short of the cutoff of 3000",
        ),
        (
            explained(ScoreStanding::AtCutoff, Some(0), Some(1_000)),
            "at or past the cutoff of 1000",
        ),
        (
            explained(ScoreStanding::Unprofiled, None, None),
            "parses it as nothing it holds",
        ),
        (explained(ScoreStanding::Unknown, None, None), "not known"),
    ] {
        let said = quality(&QualityReport {
            explained: Some(one),
            ..QualityReport::default()
        })
        .text();
        assert!(said.contains(expected), "{expected}: {said}");
        assert!(said.contains("+1700 WEB Tier 01"), "{said}");
    }
    let nobody = ScoreExplained {
        curator: None,
        ..explained(ScoreStanding::Unknown, None, None)
    };
    let said = quality(&QualityReport {
        explained: Some(nobody),
        ..QualityReport::default()
    })
    .text();
    assert!(said.contains("as no curator scores it"), "{said}");
    assert!(said.contains("Sonarr did not answer"), "{said}");
}
