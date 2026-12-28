//! Alerts that wait are counted once no run can be taken to be sending them.

use lemonfiber_fixtures::scratch::Scratch;

use super::{UndeliveredCheck, CHECK, LATE};
use crate::doctor::{Check as _, Verdict};
use crate::error::codes::notify::ALERTS_WAITING;

/// When the check runs in these cases.
const NOW: u64 = 1_800_000_000;

/// What the check answers of back-ends owed one alert raised at `at` with `attempts` made.
async fn verdict(named: &str, at: u64, attempts: u32) -> Option<Verdict> {
    let dir = Scratch::new(&format!("undelivered-{named}"));
    let path = dir.join("notify-backends.json");
    let kept = serde_json::json!({
        "schema": 1,
        "written_by": "0.1.0",
        "backends": [{
            "id": "home",
            "kind": "ntfy",
            "url": "https://ntfy.home",
            "topic": "stack",
            "chosen_by": "operator",
            "attempts": 5,
            "delays": [1],
            "proof": "unproven",
            "added": 0,
            "owed": [{
                "kind": "problem",
                "summary": "it happened",
                "urgent": false,
                "at": at,
                "attempts": attempts,
            }],
        }],
    });
    assert!(std::fs::write(&path, kept.to_string()).is_ok());
    let kept = crate::notify::backends::kept(&path);
    assert!(kept.is_ok(), "{kept:?}");
    findings(Some(path)).await
}

/// What the check answers of the back-ends kept at `path`.
async fn findings(path: Option<std::path::PathBuf>) -> Option<Verdict> {
    let check = UndeliveredCheck::new(path, NOW);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    check.run().await.pop().map(|finding| finding.verdict)
}

#[tokio::test]
async fn an_alert_waiting_since_no_console_ran_is_said_and_a_fresh_or_tried_one_is_not() {
    let waiting = verdict("waiting", NOW - LATE, 0).await;
    let Some(Verdict::Warn(problem)) = waiting else {
        unreachable!("{waiting:?}")
    };
    assert_eq!(problem.code, ALERTS_WAITING);
    assert!(problem.summary.contains("1 alert"), "{}", problem.summary);

    let fresh = verdict("fresh", NOW - LATE + 1, 0).await;
    let tried = verdict("tried", NOW - LATE, 1).await;
    assert_eq!(fresh, Some(Verdict::Pass { note: None }));
    assert_eq!(tried, Some(Verdict::Pass { note: None }));
}

#[tokio::test]
async fn back_ends_that_cannot_be_read_are_never_read_as_owed_nothing() {
    let dir = Scratch::new("undelivered-unread");
    let path = dir.join("notify-backends.json");
    assert!(std::fs::write(&path, "not a record").is_ok());
    assert!(matches!(
        findings(Some(path)).await,
        Some(Verdict::Unverified { .. })
    ));
    assert_eq!(findings(None).await, Some(Verdict::Pass { note: None }));
}
