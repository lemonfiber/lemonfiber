use super::{verdict, FaultingCheck, CHECK, WITHIN};
use crate::doctor::{Check, Verdict};
use crate::instant::Instant;
use crate::wishing::fault::{Cause, Faults, Kept};

/// The moment every reading here is made at.
const NOW: u64 = 1_800_000_000;

/// `cause` kept `times` times, last `ago` seconds before [`NOW`].
fn kept(faults: &mut Faults, cause: Cause, times: u64, ago: u64) {
    faults.insert(
        cause.code().as_str().to_owned(),
        Kept {
            times,
            last: Instant::from_seconds(NOW - ago),
        },
    );
}

/// Where the record is read from in these checks.
const KEPT: &str = "/config/asking-faults.json";

/// The check reading `faults` as the record holds them.
fn reading(faults: &Faults) -> FaultingCheck {
    let text = serde_json::to_string(faults).unwrap_or_default();
    FaultingCheck::new(
        lemonfiber_fixtures::files::Files::at(vec![(
            std::path::PathBuf::from(KEPT),
            text.as_str(),
        )]),
        Some(std::path::PathBuf::from(KEPT)),
        Instant::from_seconds(NOW),
    )
}

#[tokio::test]
async fn a_household_whose_asks_all_worked_in_the_last_day_passes() {
    let mut faults = Faults::new();
    kept(&mut faults, Cause::SearchUnanswered, 4, WITHIN);

    let found = reading(&faults).run().await;

    assert!(
        matches!(found.as_slice(), [finding] if finding.check == CHECK
            && matches!(finding.verdict, Verdict::Pass { .. })),
        "{found:?}"
    );
}

/// The record, read through the filesystem, is what the check reports from.
#[tokio::test]
async fn the_record_kept_beside_the_configuration_is_what_the_check_reads() {
    let mut faults = Faults::new();
    kept(&mut faults, Cause::AskUntaken, 1, 30);

    let found = reading(&faults).run().await;
    let unread = FaultingCheck::new(
        lemonfiber_fixtures::files::Files::empty(),
        None,
        Instant::from_seconds(NOW),
    )
    .run()
    .await;

    assert!(
        matches!(found.as_slice(), [finding] if matches!(&finding.verdict,
            Verdict::Warn(problem) if problem.code == Cause::AskUntaken.code()
                && problem.summary.ends_with("1 time in the last day"))),
        "{found:?}"
    );
    assert!(
        matches!(unread.as_slice(), [finding] if matches!(finding.verdict, Verdict::Pass { .. })),
        "{unread:?}"
    );
}

/// Each cause of the last day is named by its code, how many times and when last, with the
/// sentence the registry declares for it, and the warning is under the most recent.
#[test]
fn each_cause_of_the_last_day_is_named_by_its_code_with_its_sentence_the_most_recent_first() {
    let mut faults = Faults::new();
    kept(&mut faults, Cause::SearchUnanswered, 3, 600);
    kept(&mut faults, Cause::HouseholdUnread, 1, 60);
    kept(&mut faults, Cause::StackUnread, 9, WITHIN + 1);

    let said = verdict(&faults, Instant::from_seconds(NOW));
    let Verdict::Warn(problem) = &said else {
        assert!(matches!(said, Verdict::Warn(_)), "{said:?}");
        return;
    };

    assert_eq!(problem.code, Cause::HouseholdUnread.code());
    assert_eq!(
        problem.summary,
        "A member was told asking isn't working 4 times in the last day"
    );
    let detail = problem.detail.clone().unwrap_or_default();
    let household = Cause::HouseholdUnread.code();
    let search = Cause::SearchUnanswered.code();
    assert!(
        detail.starts_with(&format!(
            "{household} (1 time, last at 2027-01-15T07:59:00Z): {}",
            household
                .declaration()
                .map_or("", |declared| declared.meaning())
        )),
        "{detail}"
    );
    assert!(
        detail.contains(&format!(
            "; {search} (3 times, last at 2027-01-15T07:50:00Z): {}",
            search
                .declaration()
                .map_or("", |declared| declared.meaning())
        )),
        "{detail}"
    );
    assert!(
        !detail.contains(Cause::StackUnread.code().as_str()),
        "older than a day: {detail}"
    );
}

/// A record naming anything but a cause's code says nothing: only the registry's own words
/// are ever written.
#[test]
fn a_record_naming_anything_but_a_causes_code_says_nothing() {
    let mut faults = Faults::new();
    faults.insert(
        "https://key@example.org".to_owned(),
        Kept {
            times: 1,
            last: Instant::from_seconds(NOW),
        },
    );

    assert!(matches!(
        verdict(&faults, Instant::from_seconds(NOW)),
        Verdict::Pass { .. }
    ));
}

/// A moment no calendar reaches is said in seconds rather than left out.
#[test]
fn a_moment_no_calendar_reaches_is_said_in_seconds() {
    let mut faults = Faults::new();
    faults.insert(
        Cause::StackUnread.code().as_str().to_owned(),
        Kept {
            times: 1,
            last: Instant::from_seconds(u64::MAX),
        },
    );

    let said = verdict(&faults, Instant::from_seconds(NOW));

    assert!(
        matches!(&said, Verdict::Warn(problem) if problem
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains(&format!("last at {}", u64::MAX)))),
        "{said:?}"
    );
}
