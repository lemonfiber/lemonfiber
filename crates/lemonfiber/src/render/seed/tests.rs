use super::*;
use crate::render::fixtures::*;
use lemonfiber_core::seed::{
    Assessment as SeedAssessment, Report as SeedReport, Severity as SeedSeverity,
    State as SeedState, Wiring,
};

#[test]
fn every_seed_state_says_what_became_of_the_connection() {
    let report = seed_report(vec![
        wiring("a", SeedState::Wired),
        wiring("b", SeedState::AlreadyWired),
        wiring("c", SeedState::Drifted),
        wiring("d", SeedState::Adopted),
        wiring("e", SeedState::Unmanaged),
        wiring(
            "f",
            SeedState::Observed {
                reason: "I tune this one by hand every season".to_owned(),
            },
        ),
        wiring("l", SeedState::Stale),
        wiring(
            "g",
            SeedState::Conflicted {
                yours: Some("mine".to_owned()),
                ours: "ours".to_owned(),
            },
        ),
        wiring(
            "h",
            SeedState::Conflicted {
                yours: None,
                ours: "ours".to_owned(),
            },
        ),
        wiring(
            "i",
            SeedState::Skipped {
                reason: "not up".to_owned(),
            },
        ),
        wiring(
            "j",
            SeedState::Failed {
                detail: "refused".to_owned(),
            },
        ),
        wiring(
            "k",
            SeedState::Refused {
                reason: "two arrs".to_owned(),
            },
        ),
        wiring(
            "l",
            SeedState::WouldWire {
                yours: None,
                ours: Some("/data/media/tv".to_owned()),
            },
        ),
        wiring(
            "m",
            SeedState::WouldWire {
                yours: Some("tv-sonarr".to_owned()),
                ours: Some("lemonfiber".to_owned()),
            },
        ),
        wiring(
            "n",
            SeedState::WouldWire {
                yours: None,
                ours: None,
            },
        ),
        wiring("o", SeedState::WouldAdopt),
        wiring(
            "p",
            SeedState::Unmatched {
                reason: "it names no adapter".to_owned(),
            },
        ),
    ]);
    let text = seeding(&report).text();
    for phrase in [
        "wired",
        "already wired",
        "left as you set it",
        "yours, adopted",
        "found already set",
        "yours for now",
        "you declared it unmanaged",
        "I tune this one by hand every season",
        "conflict — both you and the default changed it",
        "you set “mine”",
        "you cleared it",
        "skipped",
        "refused",
        "would be set to “/data/media/tv”",
        "would be changed from “tv-sonarr” to “lemonfiber”",
        "would be set to a newly generated value",
        "would be adopted",
        "reached by nothing here",
        "it names no adapter",
    ] {
        assert!(text.contains(phrase), "missing {phrase}");
    }
}

#[test]
fn a_connection_left_off_says_so_and_why() {
    let report = seed_report(vec![wiring(
        "q",
        SeedState::LeftOff {
            reason: "somebody switched it off there".to_owned(),
        },
    )]);
    let text = seeding(&report).text();
    assert!(
        text.contains("  · q   left off\n      somebody switched it off there"),
        "{text}"
    );
}

#[test]
fn a_claimed_part_that_does_not_run_is_said_and_leaves_nothing_to_wire() {
    let report = seed_report(vec![wiring(
        "NZBHydra2 claimed",
        SeedState::NotRunning {
            reason: "NZBHydra2 is not running, so who holds it was not asked".to_owned(),
        },
    )]);
    let text = seeding(&report).text();
    assert!(
        text.contains("NZBHydra2 claimed   not running, and not asked")
            && text.contains("who holds it was not asked")
            && text.contains("Everything is wired."),
        "{text}"
    );
}

#[test]
fn a_connection_not_granted_names_the_credential_and_the_grant_that_cures_it() {
    let report = seed_report(vec![wiring(
        "q",
        SeedState::NotGranted {
            credential: "LIBRARY_CURATE_TV_API_KEY".to_owned(),
            cure: "lemonfiber credentials grant comics LIBRARY_CURATE_TV_API_KEY".to_owned(),
        },
    )]);
    let text = seeding(&report).text();
    assert!(
        text.contains("not granted — LIBRARY_CURATE_TV_API_KEY does not cross until you grant it")
            && text.contains("lemonfiber credentials grant comics LIBRARY_CURATE_TV_API_KEY"),
        "{text}"
    );
}

#[test]
fn a_client_taken_back_says_so_in_both_tenses() {
    let report = seed_report(vec![
        wiring("q", SeedState::TakenBack),
        wiring("r", SeedState::WouldTakeBack),
    ]);
    let text = seeding(&report).text();
    assert!(
        text.contains("q   taken back — nothing here answers for it"),
        "{text}"
    );
    assert!(text.contains("r   would be taken back"), "{text}");
}

#[test]
fn a_kept_edit_names_its_file_and_the_command_that_puts_the_preset_back() {
    let report = seed_report(vec![wiring(
        "Sonarr's quality profiles",
        SeedState::Kept {
            path: "recyclarr.yml".to_owned(),
        },
    )]);

    assert!(seeding(&report).text().contains(
        "Sonarr's quality profiles   your edit to recyclarr.yml kept (run `lemonfiber quality reapply` to put the preset back over it)"
    ));
}

/// A rehearsal's last lines are the two an operator has to read: what a real run
/// would still have to do, and that this one did none of it.
#[test]
fn a_rehearsed_pass_says_it_wrote_nothing_and_what_running_it_for_real_would_take() {
    let waiting = SeedReport {
        wirings: vec![wiring(
            "a",
            SeedState::WouldWire {
                yours: None,
                ours: Some("http://sonarr:8989".to_owned()),
            },
        )],
        assessment: SeedAssessment::Assessed,
        rehearsed: true,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    };
    let text = seeding(&waiting).text();
    assert!(text.contains("1 left to wire — run it again without --dry-run."));
    assert!(text.contains("Nothing was written."));
    assert!(
        !text.contains("again once ready"),
        "a rehearsal that tells them to run it again has told them it ran: {text}"
    );

    let settled = SeedReport {
        wirings: vec![wiring("a", SeedState::AlreadyWired)],
        assessment: SeedAssessment::Assessed,
        rehearsed: true,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    };
    let done = seeding(&settled).text();
    assert!(done.contains("a real run would change nothing"), "{done}");
    assert!(done.contains("Nothing was written."), "{done}");
}

#[test]
fn a_drift_that_breaks_the_stack_is_raised_beneath_its_line() {
    let report = seed_report(vec![Wiring {
        connection: "root folder".to_owned(),
        state: SeedState::Drifted,
        severity: SeedSeverity::Warning {
            breakage: "the path does not exist".to_owned(),
            remediation: "create it".to_owned(),
        },
    }]);
    let text = seeding(&report).text();
    assert!(text.contains("! the path does not exist"));
    assert!(text.contains("→ create it"));
    assert!(text.contains("1 drifted in a way that breaks the stack"));
}

#[test]
fn what_a_seed_still_owes_is_the_last_thing_said() {
    // Everything settled.
    assert!(seeding(&seed_report(vec![wiring("a", SeedState::Wired)]))
        .text()
        .contains("Everything is wired."));
    // Outstanding but nothing blocked.
    let waiting = seed_report(vec![wiring(
        "a",
        SeedState::Skipped {
            reason: "not up".to_owned(),
        },
    )]);
    assert!(seeding(&waiting).text().contains("1 left to wire"));
    // Everything outstanding is blocked.
    let blocked = seed_report(vec![wiring(
        "a",
        SeedState::Refused {
            reason: "two arrs".to_owned(),
        },
    )]);
    assert!(seeding(&blocked).text().contains("1 to resolve"));
    // A mix of the two.
    let mixed = seed_report(vec![
        wiring(
            "a",
            SeedState::Refused {
                reason: "two arrs".to_owned(),
            },
        ),
        wiring(
            "b",
            SeedState::Skipped {
                reason: "not up".to_owned(),
            },
        ),
    ]);
    assert!(seeding(&mixed)
        .text()
        .contains("2 left: 1 to wire once ready"));
}

#[test]
fn a_lost_baseline_says_drift_could_not_be_assessed() {
    let report = SeedReport {
        wirings: vec![wiring("a", SeedState::Wired)],
        assessment: SeedAssessment::Unassessable,
        rehearsed: false,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    };
    assert!(seeding(&report).text().contains("could not be read"));
}

/// A pass that left work names the command that finishes it, and the footnote under it
/// does not explain that command as torrent seeding.
#[test]
fn a_pass_with_work_left_names_the_command_and_explains_no_seeding() {
    let waiting = seed_report(vec![wiring(
        "a",
        SeedState::Skipped {
            reason: "not up".to_owned(),
        },
    )]);
    let text = seeding(&waiting).text();

    assert!(
        text.contains("1 left to wire — run `lemonfiber seed` again once ready."),
        "{text}"
    );
    let told = crate::render::glossary::footnotes(
        &text,
        true,
        &lemonfiber_core::acknowledged::Acknowledged::none(),
    )
    .text();
    assert!(!told.contains("seed —"), "{told}");
}

#[test]
fn a_connection_taken_up_by_a_restart_says_what_restarted() {
    let report = seed_report(vec![wiring(
        "a",
        SeedState::Restarted {
            service: "recyclarr".to_owned(),
            left: None,
        },
    )]);
    assert!(seeding(&report)
        .text()
        .contains("wired, recyclarr restarted to take it up"));
}

#[test]
fn a_restart_that_left_a_sibling_as_it_was_says_why() {
    let report = seed_report(vec![wiring(
        "a",
        SeedState::Restarted {
            service: "cross-seed".to_owned(),
            left: Some("cross-seed-rehearsal was left as it is: it is held back".to_owned()),
        },
    )]);
    let text = seeding(&report).text();
    assert!(
        text.contains("wired, cross-seed restarted to take it up")
            && text.contains("cross-seed-rehearsal was left as it is: it is held back"),
        "{text}"
    );
}

#[test]
fn a_seed_whose_stop_of_a_part_failed_says_it_under_its_refusal() {
    let report = SeedReport {
        unstopped: vec![lemonfiber_core::model::Unstopped {
            service: "answering".to_owned(),
            because: "it would not stop".to_owned(),
        }],
        ..seed_report(vec![wiring("a", SeedState::Wired)])
    };

    let text = seeding(&report).text();

    assert!(
        text.contains(
            "LIFE-19: answering could not be claimed and is still running, since stopping it \
             again failed: it would not stop"
        ),
        "{text}"
    );
}
