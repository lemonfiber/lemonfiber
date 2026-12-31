//! What a watch and a preview say: what was stopped or kept, and what would start.

use super::super::*;
use crate::render::fixtures::*;
use lemonfiber_core::docker::{Condition, State};
use lemonfiber_core::model::{StatusReport, SupervisionReport, Vigil};
use lemonfiber_core::stack::closure::{Filtered, Footprint, Running};

#[test]
fn a_watch_reports_whether_it_stopped_what_it_guarded() {
    assert!(watch(&a_watch()).text().contains("stopped: media"));
    let stranded = SupervisionReport {
        stopped: false,
        ..a_watch()
    };
    assert!(watch(&stranded).text().contains("could not stop media"));
}

#[test]
fn a_watch_over_no_form_named_says_it_was_the_whole_stack() {
    for (stopped, said) in [
        (true, "stopped: the whole stack"),
        (false, "could not stop the whole stack — check"),
    ] {
        let whole = SupervisionReport {
            stopped,
            forms: Vec::new(),
            ..a_watch()
        };
        let text = watch(&whole).text();
        assert!(text.contains(said), "{text}");
    }
}

#[test]
fn a_watch_names_each_service_it_stopped_and_each_it_could_not() {
    let part = SupervisionReport {
        stopped: false,
        services: vec!["sonarr".to_owned(), "radarr".to_owned()],
        unstopped: vec![lemonfiber_core::model::Unstopped {
            service: "jellyfin".to_owned(),
            because: "it had not stopped after 60 seconds".to_owned(),
        }],
        outside: vec![lemonfiber_core::model::Unguarded {
            service: "prowlarr".to_owned(),
            command: vec!["docker".to_owned(), "stop".to_owned(), "0f1e2d".to_owned()],
        }],
        ..a_watch()
    };
    let text = watch(&part).text();
    assert!(text.contains("no longer running: sonarr, radarr"), "{text}");
    assert!(
        text.contains("still running: jellyfin: it had not stopped after 60 seconds"),
        "{text}"
    );
    assert!(
        text.contains("prowlarr is not guarded") && text.contains("docker stop 0f1e2d stops it"),
        "{text}"
    );
}

#[test]
fn a_rehearsed_watch_prints_the_invocation_it_would_run_and_the_guard_it_would_keep() {
    let rehearsed = SupervisionReport {
        forms: Vec::new(),
        would: Some(Vigil {
            root: "/srv/library".to_owned(),
            every: 5,
            command: vec!["docker".to_owned(), "compose".to_owned(), "stop".to_owned()],
        }),
        ..a_watch()
    };
    let text = watch(&rehearsed).text();
    assert!(text.contains("docker compose stop"), "{text}");
    assert!(text.contains("/srv/library"), "{text}");
    assert!(text.contains("every 5s"), "{text}");
    assert!(
        text.contains("the whole stack"),
        "naming no form is a guard over all of them: {text}"
    );
    assert!(
        !text.contains("the watch ended"),
        "nothing ended, and saying so would be the rehearsal claiming to be the thing: {text}"
    );
}

/// A rehearsed watch over named forms says which ones it would stop.
///
/// The counterpart above names none and gets the sentence for all of them, and both
/// halves are worth pinning because an operator setting a guard is deciding exactly
/// this: whether the thing that goes down when the drive does is the part they meant
/// or the whole stack. A line that ended in nothing would read as a guard that stops
/// nothing, and one that said "the whole stack" over two named forms would read as a
/// far bigger promise than the guard makes.
#[test]
fn a_rehearsed_watch_over_named_forms_says_which_ones_it_would_stop() {
    let rehearsed = SupervisionReport {
        forms: vec!["library".to_owned(), "search".to_owned()],
        would: Some(Vigil {
            root: "/srv/library".to_owned(),
            every: 5,
            command: vec!["docker".to_owned(), "compose".to_owned(), "stop".to_owned()],
        }),
        ..a_watch()
    };

    let text = watch(&rehearsed).text();

    assert!(text.contains("stopping library, search"), "{text}");
    assert!(
        !text.contains("the whole stack"),
        "a guard over two named forms was described as one over all of them: {text}"
    );
}

#[test]
fn a_watch_read_by_a_script_is_the_envelope_every_other_answer_arrives_in() {
    // Through the outcome rather than through a rendering of its own, so a
    // guard cannot come to describe its ending differently from the rest.
    let json =
        crate::render::machine_readable(&lemonfiber_core::app::Outcome::Watch(a_watch())).text();
    assert!(json.contains(r#""kind":"watch""#), "{json}");
    assert!(json.contains(r#""stopped":true"#), "{json}");
}

/// Each way a footprint can stand, said as the stack's estimate every time.
#[test]
fn a_preview_states_the_memory_the_stack_estimates() {
    let said = |estimated_mib, unestimated: &[&str]| {
        let plan = Plan {
            footprint: Footprint {
                estimated_mib,
                unestimated: unestimated.iter().map(|id| (*id).to_owned()).collect(),
            },
            ..a_plan("tv", Vec::new())
        };
        preview(&plan).text()
    };
    assert!(!said(0, &[]).contains("memory"));
    assert!(said(0, &["sonarr"]).contains("the stack states no memory estimate for sonarr"));
    assert!(said(900, &[]).contains("the stack estimates about 900 MiB of memory"));
    let partial = said(900, &["sonarr", "bazarr"]);
    assert!(
        partial.contains(
            "about 900 MiB of memory, leaving out sonarr, bazarr, which state no estimate"
        ),
        "{partial}"
    );
}

/// Status says which forms are running and what they left out, beside the services.
#[test]
fn a_status_report_names_the_running_forms_and_what_they_left_out() {
    let report = StatusReport {
        forms: Vec::new(),
        active_forms: vec!["tv".to_owned(), "movies".to_owned()],
        filtered: vec![Filtered {
            id: "gluetun".to_owned(),
            name: "Gluetun".to_owned(),
            profile: "torrent".to_owned(),
            needs: Protocol::Torrent,
            forms: vec!["tv".to_owned(), "movies".to_owned()],
        }],
        condition: Condition::Active,
        undeclared: Vec::new(),
        services: vec![service("sonarr", State::Healthy, None)],
        scheduled: Vec::new(),
        disturbs: lemonfiber_core::model::Disturbances::all(lemonfiber_core::app::PATIENCE),
        waiting: Vec::new(),
        marked: Vec::new(),
        nonconforming: Vec::new(),
        low: Vec::new(),
    };
    let text = status(&report).text();
    assert!(text.contains("running for: tv, movies"), "{text}");
    assert!(
        text.contains("left out: Gluetun — no VPN and torrent client are configured"),
        "{text}"
    );
}

#[test]
fn a_preview_names_what_is_already_running_and_says_nothing_where_nothing_is() {
    let plan = Plan {
        services: vec!["sonarr".to_owned(), "bazarr".to_owned()],
        ..a_plan("tv", Vec::new())
    };
    let some = preview(&Plan {
        running: Running::Read(vec!["bazarr".to_owned()]),
        ..plan.clone()
    })
    .text();
    assert!(
        some.contains("already running, and left as they are: bazarr"),
        "{some}"
    );
    for quiet in [Running::Read(Vec::new()), Running::Unasked] {
        let said = preview(&Plan {
            running: quiet,
            ..plan.clone()
        })
        .text();
        assert!(!said.contains("already running"), "{said}");
    }
}

#[test]
fn a_preview_that_could_not_read_what_is_running_says_so() {
    let text = preview(&Plan {
        running: Running::Unread,
        ..a_plan("tv", Vec::new())
    })
    .text();
    assert!(
        text.contains("whether any of these are already running could not be read"),
        "{text}"
    );
}

#[test]
fn what_a_start_would_take_from_the_watcher_is_said_before_it_and_nothing_where_it_takes_none() {
    let mut report = a_lifecycle("up", a_plan("media", Vec::new()));
    assert_eq!(unwatching(&report).text(), "");
    report.watched = Some("The outside watcher would lose its monitor of sonarr".to_owned());
    assert!(unwatching(&report)
        .text()
        .contains("would lose its monitor of sonarr"));
}
