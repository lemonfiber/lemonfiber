use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::support::{Recording, Scripted, refused, spoke};

use super::{MOST, asked, counted, not_awake, paired, spans};

/// 2026-12-28T00:00:00Z.
const MIDNIGHT: u64 = 1_798_416_000;

/// An event as the log writes one, by its provider, its id, when it was written and what it
/// carries.
fn event(provider: &str, id: u32, at: &str, data: &[(&str, &str)]) -> String {
    let data: String = data
        .iter()
        .flat_map(|(name, value)| ["<Data Name='", name, "'>", value, "</Data>"])
        .collect();
    format!(
        "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System>\
         <Provider Name='Microsoft-Windows-{provider}' Guid='{{0}}'/><EventID>{id}</EventID>\
         <TimeCreated SystemTime='2026-12-28T{at}Z'/></System>\
         <EventData>{data}</EventData></Event>"
    )
}

/// A resume from sleep.
fn resumed(slept: &str, woke: &str) -> String {
    event(
        "Power-Troubleshooter",
        1,
        woke,
        &[
            ("SleepTime", &format!("2026-12-28T{slept}Z")),
            ("WakeTime", &format!("2026-12-28T{woke}Z")),
        ],
    )
}

/// The seconds the machine was not awake for between one and nine o'clock, by `events`.
fn away(events: &[String]) -> Option<u64> {
    let (since, until) = (MIDNIGHT + 3_600, MIDNIGHT + 9 * 3_600);
    spans(&events.concat(), since, until).map(|found| counted(found, since, until))
}

#[test]
fn a_log_with_nothing_in_it_says_the_machine_never_slept() {
    assert_eq!(away(&[]), Some(0));
}

#[test]
fn each_way_a_machine_is_away_counts_as_long_as_it_lasted() {
    assert_eq!(
        away(&[resumed("02:00:00.5000000", "04:00:00.0000000")]),
        Some(2 * 3_600)
    );
    assert_eq!(
        away(&[
            event("Kernel-Power", 506, "02:00:00", &[]),
            event("Kernel-Power", 507, "03:00:00", &[]),
        ]),
        Some(3_600),
        "modern standby"
    );
    assert_eq!(
        away(&[
            event("Kernel-General", 12, "05:00:00", &[]),
            event("Kernel-General", 13, "02:00:00", &[]),
        ]),
        Some(3 * 3_600),
        "switched off, whichever order the log says it in"
    );
}

#[test]
fn a_clock_set_forward_is_time_nobody_lived_and_one_set_back_adds_none() {
    let set = |old: &str, new: &str| {
        event(
            "Kernel-General",
            1,
            new,
            &[
                ("NewTime", &format!("2026-12-28T{new}Z")),
                ("OldTime", &format!("2026-12-28T{old}Z")),
            ],
        )
    };
    assert_eq!(away(&[set("02:00:00", "08:00:00")]), Some(6 * 3_600));
    assert_eq!(away(&[set("08:00:00", "02:00:00")]), Some(0));
}

#[test]
fn stretches_that_overlap_count_once_and_only_what_was_asked_about_counts() {
    assert_eq!(
        away(&[
            resumed("00:00:00", "02:00:00"),
            resumed("03:00:00", "05:00:00"),
            event("Kernel-Power", 506, "04:00:00", &[]),
            event("Kernel-Power", 507, "06:00:00", &[]),
        ]),
        Some(4 * 3_600)
    );
}

#[test]
fn a_stretch_half_said_is_never_read_as_time_awake() {
    assert_eq!(paired(vec![], vec![50], 10, 100), vec![(10, 50)]);
    assert_eq!(
        paired(vec![60], vec![50], 10, 100),
        vec![(10, 50), (60, 100)]
    );
    assert_eq!(
        paired(vec![20], vec![30, 50], 10, 100),
        vec![(20, 30), (30, 50)]
    );
}

#[test]
fn a_log_that_cannot_be_understood_or_says_too_much_says_nothing() {
    assert_eq!(away(&["no such log".to_owned()]), None);
    assert_eq!(away(&[event("Kernel-Power", 42, "02:00:00", &[])]), None);
    assert_eq!(away(&[event("Kernel-Power", 506, "teatime", &[])]), None);
    assert_eq!(
        away(&[event("Power-Troubleshooter", 1, "02:00:00", &[])]),
        None
    );
    let many = vec![event("Kernel-Power", 506, "02:00:00", &[]); MOST];
    assert_eq!(away(&many), None);
}

#[test]
fn the_log_is_asked_once_for_those_events_alone_and_no_further_back_than_it_matters() {
    let argv = asked(90);
    assert_eq!(
        argv.get(..5).map(<[String]>::concat),
        Some("wevtutilqeSystem/f:xml/c:1000".to_owned())
    );
    let query = argv.last().map(String::as_str).unwrap_or_default();
    assert!(query.contains("timediff(@SystemTime) <= 90000"), "{query}");
    assert!(!query.contains('"') && !query.contains("  "), "{query}");
}

#[tokio::test(start_paused = true)]
async fn a_log_that_is_not_read_says_why_and_a_read_one_says_how_long() {
    let answered =
        |runner: Recording| async move { not_awake(&runner, MIDNIGHT, MIDNIGHT + 60).await };
    let slept = event("Kernel-Power", 507, "00:00:30", &[]);
    assert_eq!(
        answered(Recording::answering(Ok(spoke(&slept)))).await,
        Ok(30)
    );

    for (runner, why) in [
        (
            Recording::answering(Ok(spoke(""))).taking(Duration::from_secs(60)),
            "did not answer in time",
        ),
        (
            Recording::answering(Ok(refused("denied"))),
            "could not be read",
        ),
        (
            Recording::answering(Ok(spoke("no such log"))),
            "could not be understood",
        ),
    ] {
        let said = answered(runner).await.err().unwrap_or_default();
        assert!(said.contains(why), "{said}");
    }
    let absent: Arc<dyn crate::ports::Runner> =
        Arc::new(Scripted(Err(crate::ports::process::Failure::NotFound {
            program: "wevtutil".to_owned(),
        })));
    let said = not_awake(absent.as_ref(), MIDNIGHT, MIDNIGHT + 60).await;
    assert!(said.is_err_and(|why| why.contains("cannot be read here")));
}
