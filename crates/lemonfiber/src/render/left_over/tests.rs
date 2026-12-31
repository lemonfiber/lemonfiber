use lemonfiber_core::model::{LeftOver, LifecycleReport};

use super::{left_over, watched};
use crate::render::fixtures::{a_lifecycle, a_plan};

/// What a start whose report is as `change` makes it says.
fn said(change: impl FnOnce(&mut LifecycleReport)) -> String {
    let mut report = a_lifecycle("up", a_plan("media", Vec::new()));
    report.passing = Some("no image is published".to_owned());
    change(&mut report);
    left_over(&report).text()
}

#[test]
fn a_pass_service_left_out_says_why_and_one_taken_away_says_what_it_means() {
    let out = said(|_| ());
    let away = said(|report| report.unwatched = Some("Live TV does not play".to_owned()));

    assert!(
        out.contains("left out: pass — no image is published"),
        "{out}"
    );
    assert!(away.contains("Live TV does not play"), "{away}");
    assert!(!away.contains("left out"), "{away}");
}

#[test]
fn each_container_left_over_is_named_with_what_removes_it() {
    let left = |cut_off| LeftOver {
        service: "readarr".to_owned(),
        remove: "docker rm --force 0123456789ab".to_owned(),
        cut_off,
    };
    let still = said(|report| report.left_over = vec![left(false)]);
    let cut = said(|report| report.left_over = vec![left(true)]);

    assert!(
        still.contains("readarr") && still.contains("`docker rm --force 0123456789ab`"),
        "{still}"
    );
    assert!(!still.contains("cut off"), "{still}");
    assert!(cut.contains("readarr is cut off"), "{cut}");
}

/// A run a stop does not reach is named with what ends it, and nothing is said where none is.
#[test]
fn a_run_that_went_on_after_a_stop_is_named_with_what_ends_it() {
    let run = lemonfiber_core::model::StillGoing {
        service: "recyclarr".to_owned(),
        stop: "docker stop 1a2b".to_owned(),
    };

    let named = super::still_going(&[run]).text();

    assert!(named.contains("a run of recyclarr"), "{named}");
    assert!(
        named.contains("End it now with `docker stop 1a2b`"),
        "{named}"
    );
    assert!(super::still_going(&[]).text().is_empty());
}

/// A step that did not follow is named with why and what to do, its command where it has one,
/// and nothing is said where every step came through.
#[test]
fn a_step_that_did_not_follow_is_named_with_why_and_what_to_do() {
    let left = |command: Option<&str>| lemonfiber_core::model::Unsettled {
        step: "The proxy's routes".to_owned(),
        why: "its table was changed by hand".to_owned(),
        remedy: lemonfiber_error::Remedy {
            action: "Do what it says".to_owned(),
            detail: command.map(str::to_owned),
            by_hand: false,
        },
    };

    let named = super::unsettled(&[left(Some("lemonfiber seed")), left(None)]).text();

    assert!(named.contains("What was done left this open:"), "{named}");
    assert!(
        named.contains("The proxy's routes: its table was changed by hand"),
        "{named}"
    );
    assert!(
        named.contains("Do what it says: `lemonfiber seed`"),
        "{named}"
    );
    assert!(named.trim_end().ends_with("Do what it says"), "{named}");
    assert!(super::unsettled(&[]).text().is_empty());
}

#[test]
fn what_the_outside_watcher_lost_is_said_where_it_lost_any() {
    let said = watched(Some("Taken away from it, with their history: komga")).text();

    assert!(said.contains("Taken away from it"), "{said}");
    assert!(watched(None).text().is_empty());
}
