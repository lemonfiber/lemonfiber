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
        (Disposition::Held, false, "Not saved"),
        (Disposition::Reapplied, true, "overwriting your customised"),
        (Disposition::Reapplied, false, "already in step"),
        (
            Disposition::WouldReapply,
            true,
            "Would reapply the preset, overwriting",
        ),
        (Disposition::WouldReapply, false, "already in step"),
        (Disposition::Shown, true, "no longer authoritative"),
    ] {
        let report = QualityReport {
            rehearsed: false,
            choices: vec![preset(false)],
            music: Some(music_pick()),
            customised,
            overwritten: None,
            offered: lemonfiber_core::model::QualityOffered::default(),
            sync: Vec::new(),
            changes: None,
            disposition,
        };
        let text = quality(&report).text();
        assert!(text.contains(expected), "{disposition:?}: {text}");
    }
    // Shown with an untouched config says nothing extra.
    let plain = QualityReport {
        rehearsed: false,
        choices: vec![preset(false)],
        music: None,
        customised: false,
        overwritten: None,
        offered: lemonfiber_core::model::QualityOffered::default(),
        sync: Vec::new(),
        changes: None,
        disposition: Disposition::Shown,
    };
    assert!(!quality(&plain).text().contains("authoritative"));
}

/// Consent to an overwrite is consent to something the operator was shown.
#[test]
fn a_reapply_that_replaced_an_edit_shows_which_lines_went() {
    for disposition in [Disposition::Reapplied, Disposition::WouldReapply] {
        let report = QualityReport {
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
        rehearsed: false,
        choices: vec![preset(false)],
        music: None,
        customised: false,
        overwritten: None,
        offered: lemonfiber_core::model::QualityOffered::default(),
        sync: Vec::new(),
        changes: None,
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
            }],
            ..QualityReport::default()
        };
        let said = quality(&report).text();
        assert!(said.contains("Sonarr's quality profiles: "), "{said}");
        assert!(said.contains(expected), "{state:?}: {said}");
        assert_eq!(said.contains("the reason"), why.is_some(), "{said}");
    }
}
