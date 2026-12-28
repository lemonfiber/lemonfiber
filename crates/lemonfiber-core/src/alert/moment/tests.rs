use super::{Alert, Moment};
use crate::condition::{Condition, Fault};
use crate::error::{Remedy, Severity};
use crate::instant::Instant;

/// What a check reports, with what it costs and something to do about it.
fn wrong(severity: Severity, summary: &str) -> Fault {
    Fault::new(
        "queue.stalled",
        severity,
        summary,
        "nothing is arriving for them",
        "look at it",
    )
}

/// A condition raised at a fixed moment.
fn raised() -> Condition {
    Condition::raised(
        "queue.stalled",
        &wrong(Severity::Warning, "two downloads have not moved"),
        Instant::from_seconds(1000),
    )
}

#[test]
fn an_alert_carries_what_happened_what_it_means_and_what_to_do() {
    // All three or it is a notification, which is a different and worse thing:
    // an operator handed an event and an instruction has to supply the
    // judgement in between, which is the work this was supposed to save.
    let parts =
        Alert::of(&raised(), None).map(|alert| (alert.summary, alert.meaning, alert.remedies));
    assert_eq!(
        parts,
        Some((
            "two downloads have not moved".to_owned(),
            "nothing is arriving for them".to_owned(),
            vec![Remedy::new("look at it")],
        ))
    );
}

#[test]
fn a_resolution_carries_the_same_three_parts_as_its_onset() {
    // Good news said in fewer parts than bad news is how the resolution reads
    // as an afterthought rather than as the other half of what was said.
    let mut condition = raised();
    condition.clear(Instant::from_seconds(1100));
    let told = Alert::of(&condition, Some(0)).map(|alert| {
        (
            alert.moment,
            alert.summary.is_empty(),
            alert.meaning.is_empty(),
            alert.remedies.is_empty(),
        )
    });
    assert_eq!(told, Some((Moment::Resolved, false, false, false)));
}

#[test]
fn something_newly_wrong_is_worth_an_interruption() {
    let alert = Alert::of(&raised(), None);
    assert_eq!(alert.as_ref().map(|a| a.moment), Some(Moment::Onset));
    assert_eq!(
        alert.map(|a| a.said()).as_deref(),
        Some("two downloads have not moved — started")
    );
}

#[test]
fn the_same_fault_still_wrong_says_nothing() {
    // An operator told the same thing every run stops reading, which is worse
    // than never having been told.
    assert_eq!(Alert::of(&raised(), Some(0)), None);
}

#[test]
fn a_resolution_is_news_to_whoever_heard_the_onset() {
    // Told a disk filled up and never told it was fixed, an operator goes on
    // believing it.
    let mut condition = raised();
    condition.clear(Instant::from_seconds(1000));
    let alert = Alert::of(&condition, Some(0));
    assert_eq!(alert.as_ref().map(|a| a.moment), Some(Moment::Resolved));
    assert_eq!(
        alert.map(|a| a.said()).as_deref(),
        Some("two downloads have not moved — resolved"),
        "and it reads as the good news it is"
    );
}

#[test]
fn a_resolution_nobody_heard_the_onset_of_says_nothing() {
    // Something that broke and fixed itself between two runs never reached them,
    // and "it is better now" about a thing they never knew was worse is noise.
    let mut condition = raised();
    condition.clear(Instant::from_seconds(1000));
    assert_eq!(Alert::of(&condition, None), None);
}

#[test]
fn a_resolution_carries_the_weight_of_what_resolved() {
    // "The critical thing is over" deserves the attention the critical thing had.
    let mut condition = Condition::raised(
        "vpn.leak",
        &Fault::new(
            "vpn.leak",
            Severity::Critical,
            "leaking",
            "this connection's address is visible to every peer",
            "look at it",
        ),
        Instant::from_seconds(1000),
    );
    condition.clear(Instant::from_seconds(2000));
    assert_eq!(
        Alert::of(&condition, Some(0)).map(|a| a.severity),
        Some(Severity::Critical)
    );
}

#[test]
fn only_a_critical_onset_interrupts_someone_who_asked_for_quiet() {
    let critical = Condition::raised(
        "vpn.leak",
        &Fault::new(
            "vpn.leak",
            Severity::Critical,
            "leaking",
            "this connection's address is visible to every peer",
            "look at it",
        ),
        Instant::from_seconds(1000),
    );
    assert!(Alert::of(&critical, None).is_some_and(|a| a.overrides_quiet()));

    // Good news can wait for morning.
    let mut over = critical.clone();
    over.clear(Instant::from_seconds(2000));
    assert!(Alert::of(&over, Some(0)).is_some_and(|a| !a.overrides_quiet()));

    // And a warning is not an emergency however new it is.
    assert!(Alert::of(&raised(), None).is_some_and(|a| !a.overrides_quiet()));
}

#[test]
fn an_alert_carries_the_exit_code_beside_its_summary() {
    let condition = Condition::raised(
        "service.sonarr",
        &wrong(Severity::Error, "sonarr stopped with an error").exited(Some(137)),
        Instant::from_seconds(1000),
    );
    let carried = Alert::of(&condition, None).map(|alert| (alert.summary, alert.exit));
    assert_eq!(
        carried,
        Some(("sonarr stopped with an error".to_owned(), Some(137)))
    );
}

/// An onset and the resolution that ends it are named alike, and the next time the same
/// thing goes wrong is named afresh, so a client closes what it opened by name alone.
#[test]
fn an_onset_and_its_resolution_share_a_name_and_a_recurrence_does_not() {
    let mut condition = raised();
    let onset = Alert::of(&condition, None).and_then(|alert| alert.id);
    condition.clear(Instant::from_seconds(1100));
    let resolved = Alert::of(&condition, Some(0)).and_then(|alert| alert.id);
    condition.raise(
        &wrong(Severity::Warning, "two downloads have not moved"),
        Instant::from_seconds(1200),
    );
    let again = Alert::of(&condition, Some(0)).and_then(|alert| alert.id);

    assert_eq!(onset.as_deref(), Some("queue.stalled#0"));
    assert_eq!(resolved, onset);
    assert_eq!(again.as_deref(), Some("queue.stalled#1"));
}

/// An alert whose remedies are `remedies`.
fn offering(remedies: Vec<Remedy>) -> Option<Alert> {
    Alert::of(&raised(), None).map(|alert| Alert { remedies, ..alert })
}

#[test]
fn a_message_tells_every_remedy_with_its_command() {
    let told = offering(vec![
        Remedy::new("Bring it back").with_detail("lemonfiber up"),
        Remedy::new("Read its log"),
    ])
    .map(|alert| alert.told());
    assert_eq!(
        told.as_deref(),
        Some(
            "two downloads have not moved — started\n\
             What to do: Bring it back (lemonfiber up)\n\
             Or: Read its log"
        )
    );
}

#[test]
fn a_message_with_no_room_tells_the_first_remedy_and_where_the_rest_is() {
    let told = offering(vec![
        Remedy::new("Bring it back").with_detail("lemonfiber up"),
        Remedy::new("x".repeat(super::MOST_TOLD)),
    ])
    .map(|alert| alert.told());
    assert_eq!(
        told.as_deref(),
        Some(
            "two downloads have not moved — started\n\
             What to do: Bring it back (lemonfiber up)\n\
             The console holds what else to try: lemonfiber ui"
        )
    );
}

#[test]
fn a_message_that_something_is_over_or_that_offers_nothing_is_its_line_alone() {
    let mut over = raised();
    over.clear(Instant::from_seconds(1100));
    for alert in [Alert::of(&over, Some(0)), offering(Vec::new())] {
        assert_eq!(
            alert.as_ref().map(Alert::told),
            alert.as_ref().map(Alert::said)
        );
        assert!(alert.is_some());
    }
}
