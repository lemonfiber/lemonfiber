use crate::app::{Command, Diagnosing, ReadingLogs, Restarting, Teardown, Waiting};
use crate::doctor::Narrowing;

/// A diagnosis somebody asked for is an answer, also where it disturbs what runs.
#[test]
fn a_diagnosis_only_answers() {
    for disruptive in [false, true] {
        let asked = Command::Doctor(Diagnosing {
            narrowing: Narrowing::Suite,
            disruptive,
            by_hand: true,
            accept: None,
        });
        assert!(asked.only_answers(), "{disruptive}");
    }
}

/// What starts, stops or fetches says what it does as it goes, and so does a read of the logs.
#[test]
fn what_acts_and_what_reads_the_logs_goes_on_saying() {
    for asked in [
        Command::Up {
            forms: Vec::new(),
            offer: None,
        },
        Command::Down(Teardown {
            forms: Vec::new(),
            wait: Waiting::Never,
        }),
        Command::Pull { forms: Vec::new() },
        Command::Restart(Restarting {
            forms: Vec::new(),
            services: Vec::new(),
            offer: None,
        }),
        Command::Seed,
        Command::Logs(ReadingLogs {
            forms: Vec::new(),
            services: Vec::new(),
            tail: 10,
            follow: false,
        }),
        Command::Reset {
            agreement: Some("agreed".to_owned()),
        },
    ] {
        assert!(!asked.only_answers(), "{asked:?}");
    }
}
