use super::{pausing, sharing};
use lemonfiber_core::bandwidth::{
    weigh, Answer, Cap, Capacity, Declared, Held, Holding, Limit, Measured, Metered, Paused,
    Pauses, Pausing, Period, Pulling, Respite, Rhythm, WhenExceeded,
};

/// A moment every case here reads against.
const NOW: u64 = 1_790_812_800;

/// A household sharing a measured line, on a schedule, against a cap.
fn a_household() -> Measured {
    Measured {
        declared: Declared {
            down: Some(Limit::Share(50)),
            up: Some(Limit::Share(25)),
            rhythm: Rhythm::read("07:00-23:00"),
            cap: Some(Cap {
                monthly: 100 * 1024 * 1024 * 1024,
                exceeded: WhenExceeded::Throttle,
            }),
            capacity: Some(Capacity {
                down: 10 * 1024 * 1024,
                up: 1024 * 1024,
                source: lemonfiber_core::bandwidth::capacity::Source::Observed,
                taken: NOW,
                through_tunnel: true,
            }),
            respite: None,
            stopped: false,
        },
        now: NOW,
        zone: Some("Europe/Amsterdam".to_owned()),
        clients: vec![Holding {
            client: "qbittorrent".to_owned(),
            answer: Answer::Held {
                down: Held::of(Some(5_242_880), Some(1_000), Some(900), true),
                up: Held::of(Some(262_144), Some(262_144), Some(100), true),
                period: Some(Period::Active),
            },
            pulling: None,
        }],
        metered: Some(Metered::of(
            "2026-09",
            50 * 1024 * 1024 * 1024,
            1024 * 1024 * 1024,
            vec!["qbittorrent counts only since it last started.".to_owned()],
        )),
        applied: true,
    }
}

/// The same household with its month spent and its clients stopped for it.
fn a_spent_month() -> Measured {
    let mut spent = a_household();
    spent.declared.cap = Some(Cap {
        monthly: 100,
        exceeded: WhenExceeded::Pause,
    });
    spent.metered = Some(Metered::of("2026-09", 100, 0, Vec::new()));
    for client in &mut spent.clients {
        client.pulling = Some(Pulling::Stopped);
    }
    spent
}

/// The whole report as one string, for reading claims out of.
fn shown(measured: &Measured) -> String {
    sharing(&weigh(measured)).text()
}

#[test]
fn a_share_is_never_shown_without_the_line_it_is_a_share_of() {
    let said = shown(&a_household());
    assert!(said.contains("50%"), "{said}");
    assert!(said.contains("10.0 MiB/s"), "the measured line: {said}");
    assert!(said.contains("5.0 MiB/s"), "and what it comes to: {said}");
}

#[test]
fn what_the_upload_limit_costs_the_ratio_is_said_beside_the_limit() {
    let said = shown(&a_household());
    assert!(said.contains("ratio you are earning"), "{said}");
}

#[test]
fn a_client_that_did_not_take_the_limit_is_named_with_what_to_do_about_it() {
    let said = shown(&a_household());
    assert!(said.contains("own configuration"), "{said}");
}

#[test]
fn a_client_that_would_not_answer_is_unknown_rather_than_unlimited() {
    let mut silent = a_household();
    silent.clients = vec![Holding {
        client: "qbittorrent".to_owned(),
        answer: Answer::Silent {
            said: "connection refused".to_owned(),
        },
        pulling: None,
    }];
    let said = shown(&silent);
    assert!(
        said.contains("would not answer: connection refused"),
        "{said}"
    );
    assert!(said.contains("unknown, not unlimited"), "{said}");
}

#[test]
fn a_client_reporting_nothing_in_force_and_no_rate_is_not_rendered_as_a_figure() {
    // Two absences, and neither of them is a zero. A client reporting no limit
    // has not taken the setting, and one whose throughput read failed has not
    // been measured at all — rendering either as a rate would invent the one
    // number the operator opened this report to check.
    let mut unsaid = a_household();
    unsaid.clients = vec![Holding {
        client: "qbittorrent".to_owned(),
        answer: Answer::Held {
            down: Held::of(Some(5_242_880), None, None, true),
            up: Held::of(Some(262_144), None, None, true),
            period: None,
        },
        pulling: None,
    }];
    let said = shown(&unsaid);
    assert!(said.contains("held to nothing, moving unknown"), "{said}");
    assert!(
        said.contains("own configuration"),
        "and a figure it did not take is still a setting that did not take: {said}"
    );
}

#[test]
fn what_is_never_limited_is_said_on_every_report() {
    for measured in [a_household(), Measured::default()] {
        let said = shown(&measured);
        assert!(said.contains("watching from your own library"), "{said}");
        assert!(said.contains("shape the machine's traffic"), "{said}");
    }
}

#[test]
fn a_month_says_what_it_does_not_count_beside_what_it_does() {
    let said = shown(&a_household());
    assert!(said.contains("moved in 2026-09"), "{said}");
    assert!(said.contains("is not counted here"), "{said}");
    assert!(said.contains("since it last started"), "{said}");
}

#[test]
fn a_cap_with_nothing_counting_against_it_says_so_rather_than_reading_as_empty() {
    let mut uncounted = a_household();
    uncounted.metered = None;
    let said = shown(&uncounted);
    assert!(said.contains("nothing is"), "{said}");
    assert!(
        said.contains("A cap nothing counts against is not a cap"),
        "{said}"
    );
}

#[test]
fn a_spent_cap_says_it_is_spent_rather_than_offering_nothing_left() {
    let mut spent = a_household();
    spent.metered = Some(Metered::of(
        "2026-09",
        200 * 1024 * 1024 * 1024,
        0,
        Vec::new(),
    ));
    assert!(shown(&spent).contains("The cap is spent."));
}

#[test]
fn a_line_nobody_measured_says_what_to_do_about_it() {
    let said = shown(&Measured::default());
    assert!(
        said.contains("Nothing has measured this line yet"),
        "{said}"
    );
    assert!(said.contains("say what the line carries"), "{said}");
}

#[test]
fn the_zone_the_hours_are_kept_in_is_named_and_its_absence_is_said() {
    assert!(shown(&a_household()).contains("on Europe/Amsterdam time"));
    let mut zoneless = a_household();
    zoneless.zone = None;
    assert!(shown(&zoneless).contains("keep these hours in UTC"));
}

#[test]
fn an_override_that_is_running_says_when_it_ends_itself() {
    let mut lifted = a_household();
    lifted.declared.respite = Some(Respite {
        until: NOW + 45 * 60,
    });
    let said = shown(&lifted);
    assert!(said.contains("45 minutes"), "{said}");
    assert!(said.contains("come back on their own"), "{said}");
}

#[test]
fn a_spent_cap_says_what_was_done_about_it_and_which_clients_it_was_done_to() {
    // Both, because neither is the other: the choice says what should be
    // happening and the clients say what is. A report with only the first is
    // one an operator has to take on faith.
    let said = shown(&a_spent_month());
    assert!(said.contains("The cap is spent."), "{said}");
    assert!(
        said.contains("the download clients are stopped"),
        "the choice is not only named, it is said to be in force: {said}"
    );
    assert!(said.contains("stopped, and taking nothing new"), "{said}");
}

#[test]
fn a_month_that_is_not_over_says_nothing_about_stopping_anything() {
    let said = shown(&a_household());
    assert!(!said.contains("The cap is spent"), "{said}");
    assert!(!said.contains("nothing new is fetched"), "{said}");
    assert!(!said.contains("stopped, and taking nothing new"), "{said}");
}

/// A report on two clients: one that read back `torrent`, and one nothing reached.
fn paused(asked: Pausing, torrent: Option<Pulling>, rehearsed: bool) -> Pauses {
    Pauses {
        asked,
        clients: vec![
            Paused {
                client: "qbittorrent".to_owned(),
                was: Some(Pulling::Fetching),
                now: torrent,
                unreached: None,
            },
            Paused {
                client: "sabnzbd".to_owned(),
                was: None,
                now: None,
                unreached: Some("it would not answer".to_owned()),
            },
        ],
        caution: None,
        rehearsed,
        offer: String::new(),
    }
}

#[test]
fn a_pause_names_each_client_with_what_it_read_back() {
    let said = pausing(&paused(Pausing::Pause, Some(Pulling::Stopped), false)).text();
    assert!(said.contains("asked to pause"), "{said}");
    assert!(
        said.contains("qbittorrent  stopped, and taking nothing new"),
        "{said}"
    );
    assert!(
        said.contains("sabnzbd      not reached — it would not answer"),
        "{said}"
    );
    assert!(
        said.contains("Not every client ended up where it was asked to be."),
        "{said}"
    );
}

#[test]
fn a_rehearsal_says_what_each_client_is_doing_now_and_claims_nothing_asked() {
    let said = pausing(&paused(Pausing::Resume, None, true)).text();
    assert!(
        said.contains("Resuming every download client would ask:"),
        "{said}"
    );
    assert!(said.contains("qbittorrent  fetching now"), "{said}");
    assert!(!said.contains("Not every client"), "{said}");
}

#[test]
fn a_resume_at_a_spent_cap_says_the_cap_will_stop_them_again() {
    let mut report = paused(Pausing::Resume, Some(Pulling::Fetching), false);
    report.caution = Some("This month's cap is spent.".to_owned());
    report.clients.truncate(1);
    let said = pausing(&report).text();
    assert!(said.contains("asked to resume"), "{said}");
    assert!(said.contains("This month's cap is spent."), "{said}");
    assert!(!said.contains("Not every client"), "{said}");
}

#[test]
fn a_client_that_said_nothing_is_not_described_as_doing_anything() {
    let mut report = paused(Pausing::Pause, None, true);
    report.clients.truncate(1);
    if let Some(client) = report.clients.first_mut() {
        client.was = None;
    }
    let said = pausing(&report).text();
    assert!(
        said.contains("said nothing about what it is doing"),
        "{said}"
    );
}

#[test]
fn an_hourly_wake_is_shown_as_what_it_learned_and_nothing_else_is_shown_here() {
    use lemonfiber_core::app::upkeep::UpkeepReport;
    use lemonfiber_core::app::Outcome;
    let woke = Outcome::Upkeep(UpkeepReport {
        line: None,
        unread: Some("no stack is set up here".to_owned()),
        update: lemonfiber_core::model::UpdateReport::default(),
        rehearsed: false,
    });
    let said = super::shown(&woke).text();
    assert!(
        said.starts_with("The line could not be read: no stack is set up here"),
        "{said}"
    );
    let watched = Outcome::Watched(lemonfiber_core::model::WatchedReport::default());
    assert_eq!(super::shown(&watched).text(), "");
}
