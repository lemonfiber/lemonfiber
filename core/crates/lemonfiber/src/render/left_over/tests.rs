use lemonfiber_core::model::{LeftOver, LifecycleReport};

use super::left_over;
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
