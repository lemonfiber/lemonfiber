//! The panel of what needed saying.

use super::*;

/// One alert about something that happened.
fn an_alert(summary: &str, moment: lemonfiber_core::alert::Moment) -> Alert {
    Alert {
        id: None,
        check: "service.sonarr".to_owned(),
        kind: "service.down".to_owned(),
        notification: lemonfiber_core::alert::Notification::Problem,
        moment,
        severity: lemonfiber_error::Severity::Warning,
        summary: summary.to_owned(),
        meaning: "nothing that needs it is working".to_owned(),
        remedies: vec![Remedy::new("start it")],
        affected: vec!["service.sonarr".to_owned()],
        exit: None,
    }
}

#[test]
fn an_alert_says_which_way_it_went_as_well_as_what_happened() {
    // "Sonarr is down" and "Sonarr came back" are opposite news, and a list
    // that renders them alike is one an operator has to read twice.
    let lines = said(&alerts(
        &[
            an_alert(
                "Sonarr is not running",
                lemonfiber_core::alert::Moment::Onset,
            ),
            an_alert(
                "Sonarr is running again",
                lemonfiber_core::alert::Moment::Resolved,
            ),
        ],
        WIDE,
    ));
    assert!(
        lines
            .first()
            .is_some_and(|line| line.starts_with("started"))
    );
    assert!(
        lines
            .get(1)
            .is_some_and(|line| line.starts_with("resolved"))
    );
}

/// The alerts panel is cut like every other list panel, and says so — a panel
/// that showed six of eight in silence would be read as the whole of what
/// happened.
#[test]
fn a_long_run_of_alerts_is_cut_and_says_it_was() {
    let many: Vec<Alert> = (0..SHOWN + 2)
        .map(|n| {
            an_alert(
                &format!("Sonarr said {n}"),
                lemonfiber_core::alert::Moment::Onset,
            )
        })
        .collect();

    let lines = said(&alerts(&many, WIDE));

    assert_eq!(lines.len(), SHOWN + 1);
    assert!(
        lines
            .last()
            .is_some_and(|line| line == "and 2 more alerts — 8 in all"),
        "{lines:?}"
    );
}

#[test]
fn a_quiet_stack_says_nothing_has_needed_saying() {
    // Not a blank region: an empty alerts panel is good news, and it should
    // read as good news rather than as a panel that failed to fill.
    assert_eq!(
        said(&alerts(&[], WIDE)),
        vec!["nothing has needed saying".to_owned()]
    );
}

#[test]
fn an_alert_from_a_service_cannot_take_over_the_screen() {
    // The summary quotes what a service said, which came from somewhere else.
    let evil = an_alert("gone\u{1b}[2Jaway", lemonfiber_core::alert::Moment::Onset);
    assert!(
        said(&alerts(&[evil], WIDE))
            .first()
            .is_some_and(|line| !line.contains('\u{1b}'))
    );
}
