//! What an export of the services' log lines selects: the lines `GET /api/logs` reads for
//! the same forms, services and tail, narrowed as the log viewer narrows them, handed to
//! the core to read, redact and write itself.

use lemonfiber_api::actions::{named, Arguments, Refused};
use lemonfiber_core::app::{Command, Exporting, Selecting, Surfacing};
use lemonfiber_core::logs::Level;
use lemonfiber_core::ports::docker::LogQuery;

/// The export a selection comes to.
fn export(selecting: Selecting) -> Command {
    Command::Surface(Surfacing::Export(Exporting::Selected(selecting)))
}

#[test]
fn an_export_selects_what_the_logs_read_selects_narrowed_as_the_viewer_narrows() {
    let asked = Arguments {
        forms: vec!["library".to_owned()],
        services: vec!["jellyfin".to_owned()],
        tail: Some(30),
        severity: Some("warn".to_owned()),
        text: Some("disk".to_owned()),
        ..Arguments::default()
    };

    assert_eq!(
        named("logs-export", asked).ok(),
        Some(export(Selecting {
            forms: vec!["library".to_owned()],
            services: vec!["jellyfin".to_owned()],
            tail: 30,
            least: Some(Level::Warn),
            text: Some("disk".to_owned()),
        }))
    );
}

#[test]
fn an_export_naming_nothing_reads_what_the_logs_read_begins_with_unnarrowed() {
    let blank = Arguments {
        text: Some("  ".to_owned()),
        ..Arguments::default()
    };

    assert_eq!(
        named("logs-export", blank).ok(),
        Some(export(Selecting {
            forms: Vec::new(),
            services: Vec::new(),
            tail: LogQuery::BEGIN_WITH,
            least: None,
            text: None,
        }))
    );
}

#[test]
fn a_tail_past_what_a_read_gathers_and_a_severity_no_line_is_shown_with_are_refused() {
    let tailing = |tail: u32| Arguments {
        tail: Some(tail),
        ..Arguments::default()
    };
    assert!(named("logs-export", tailing(LogQuery::AT_MOST)).is_ok());
    assert!(matches!(
        named("logs-export", tailing(LogQuery::AT_MOST + 1)),
        Err(Refused::Unrecognised { ref argument, .. }) if *argument == (LogQuery::AT_MOST + 1).to_string()
    ));

    let loud = Arguments {
        severity: Some("loud".to_owned()),
        ..Arguments::default()
    };
    assert!(matches!(
        named("logs-export", loud),
        Err(Refused::Unrecognised { ref argument, ref offered })
            if argument == "loud" && offered == "trace, debug, info, warn, error, fatal"
    ));
}
