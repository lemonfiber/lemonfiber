use super::{retried, settled, unanswered, UNANSWERED};
use crate::seed::{Assessment, Report, State, Wiring, NOT_ANSWERING};

/// A connection named `connection` that came to `state`.
fn one(connection: &str, state: State) -> Wiring {
    Wiring::settled(connection.to_owned(), state)
}

/// A connection skipped because its service was not answering.
fn silent(connection: &str) -> Wiring {
    one(
        connection,
        State::Skipped {
            reason: NOT_ANSWERING.to_owned(),
        },
    )
}

/// A pass that came to `wirings`.
fn passed(wirings: Vec<Wiring>) -> Report {
    Report {
        wirings,
        assessment: Assessment::Assessed,
        rehearsed: false,
        unstopped: Vec::new(),
        stopped: Vec::new(),
    }
}

/// Only a connection skipped for a service not answering is tried again; one skipped for
/// any other reason is left as it was.
#[test]
fn only_a_connection_its_service_did_not_answer_is_tried_again() {
    let elsewhere = one(
        "Sonarr into Bazarr",
        State::Skipped {
            reason: "not in the active form".to_owned(),
        },
    );
    assert!(unanswered(&silent("FlareSolverr into Prowlarr")));
    assert!(!unanswered(&elsewhere));
    assert!(!unanswered(&one("SABnzbd into Radarr", State::Wired)));
}

/// A connection the first pass found not answering is reported as the second found it,
/// still skipped where the second did not reach it either, and every other connection is
/// reported as the first pass found it.
#[test]
fn a_connection_not_answering_is_reported_as_the_second_try_found_it() {
    let first = passed(vec![
        one("SABnzbd into Radarr", State::Wired),
        silent("FlareSolverr into Prowlarr"),
        silent("Bazarr into Radarr"),
    ]);
    let later = passed(vec![
        one("SABnzbd into Radarr", State::AlreadyWired),
        one("FlareSolverr into Prowlarr", State::Wired),
    ]);

    let reported = retried(first, &later);

    assert_eq!(
        reported.wirings,
        vec![
            one("SABnzbd into Radarr", State::Wired),
            one("FlareSolverr into Prowlarr", State::Wired),
            silent("Bazarr into Radarr"),
        ]
    );
    assert_eq!(reported.assessment, Assessment::Assessed);
}

/// What a pass answers, given how long has gone by since the first.
type Answering = Box<dyn Fn(std::time::Duration) -> Result<Report, Box<crate::error::Problem>>>;

/// A pass on the paused clock answering as `answering` says for the time gone by.
///
/// Every test's pass is made here, so every test drives one instantiation of the wait.
fn passing(
    answering: Answering,
) -> impl FnMut() -> std::future::Ready<Result<Report, Box<crate::error::Problem>>> {
    let started = tokio::time::Instant::now();
    move || std::future::ready(answering(started.elapsed()))
}

/// A pass on the paused clock: `FlareSolverr into Prowlarr` not answering until `answers`
/// has gone by, wired from then on.
fn solver_answering(
    answers: std::time::Duration,
) -> impl FnMut() -> std::future::Ready<Result<Report, Box<crate::error::Problem>>> {
    passing(Box::new(move |elapsed| {
        let state = if elapsed >= answers {
            State::Wired
        } else {
            State::Skipped {
                reason: NOT_ANSWERING.to_owned(),
            }
        };
        Ok(passed(vec![one("FlareSolverr into Prowlarr", state)]))
    }))
}

/// A solver whose cold start outlasts two later passes is wired by a pass after it, inside
/// the window.
#[tokio::test(start_paused = true)]
async fn a_service_answering_within_the_window_is_wired_by_a_later_pass() {
    let first = passed(vec![silent("FlareSolverr into Prowlarr")]);
    let started = tokio::time::Instant::now();

    let reported = settled(
        first,
        UNANSWERED,
        solver_answering(std::time::Duration::from_secs(34)),
    )
    .await;

    assert_eq!(
        reported.wirings,
        vec![one("FlareSolverr into Prowlarr", State::Wired)]
    );
    assert_eq!(started.elapsed(), UNANSWERED.between * 3);
}

/// A service that never answers is tried as often as the window allows and no more, and
/// is reported not answering.
#[tokio::test(start_paused = true)]
async fn a_service_never_answering_is_left_skipped_once_the_window_closes() {
    let first = passed(vec![silent("FlareSolverr into Prowlarr")]);
    let started = tokio::time::Instant::now();

    let reported = settled(
        first,
        UNANSWERED,
        solver_answering(std::time::Duration::MAX),
    )
    .await;

    assert_eq!(reported.wirings, vec![silent("FlareSolverr into Prowlarr")]);
    assert_eq!(started.elapsed(), UNANSWERED.longest());
}

/// A pass with nothing left not answering asks nothing more and waits for nothing.
#[tokio::test(start_paused = true)]
async fn a_pass_with_every_service_answering_is_not_tried_again() {
    let first = passed(vec![one("SABnzbd into Radarr", State::Wired)]);
    let started = tokio::time::Instant::now();

    let reported = settled(
        first,
        UNANSWERED,
        solver_answering(std::time::Duration::MAX),
    )
    .await;

    assert_eq!(
        reported.wirings,
        vec![one("SABnzbd into Radarr", State::Wired)]
    );
    assert_eq!(started.elapsed(), std::time::Duration::ZERO);
}

/// What either pass stopped, and what either left running, is said once for each service.
#[test]
fn what_a_stop_of_either_pass_stopped_or_left_running_is_said_once_for_each_service() {
    let stopped = |service: &str| crate::model::Unclaimed {
        service: service.to_owned(),
        adapter: None,
        why: "open".to_owned(),
    };
    let left = |service: &str| crate::model::Unstopped {
        service: service.to_owned(),
        because: "it would not stop".to_owned(),
    };
    let mut first = passed(Vec::new());
    first.stopped = vec![stopped("trackarr")];
    first.unstopped = vec![left("trackarr")];
    let mut later = passed(Vec::new());
    later.stopped = vec![stopped("trackarr"), stopped("plex")];
    later.unstopped = vec![left("trackarr"), left("plex")];

    let reported = retried(first, &later);

    let stopped: Vec<&str> = reported
        .stopped
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    let unstopped: Vec<&str> = reported
        .unstopped
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    assert_eq!(stopped, ["trackarr", "plex"]);
    assert_eq!(unstopped, ["trackarr", "plex"]);
}

/// A later pass that stops on a problem ends the wait: what the pass before it did is
/// kept, each part it stopped and each service it left running among it, and each
/// connection still not answering is failed for that problem.
#[tokio::test(start_paused = true)]
async fn a_later_pass_that_fails_keeps_what_the_pass_before_it_did() {
    let mut first = passed(vec![
        silent("FlareSolverr into Prowlarr"),
        one("SABnzbd into Radarr", State::Wired),
    ]);
    first.stopped = vec![crate::model::Unclaimed {
        service: "trackarr".to_owned(),
        adapter: None,
        why: "open".to_owned(),
    }];
    first.unstopped = vec![crate::model::Unstopped {
        service: "trackarr".to_owned(),
        because: "it would not stop".to_owned(),
    }];

    let falling_over = passing(Box::new(|_| {
        Err(Box::new(crate::error::Problem::new(
            crate::error::codes::life::UNCLAIMED_RUNNING,
            "it fell over",
            "it fell over",
            crate::error::Remedy::new("try again"),
        )))
    }));

    let settled = settled(first, UNANSWERED, falling_over).await;

    assert_eq!(
        settled.wirings,
        [
            one(
                "FlareSolverr into Prowlarr",
                State::Failed {
                    detail: "its service was not answering, and it could not be tried again: \
                             it fell over"
                        .to_owned()
                }
            ),
            one("SABnzbd into Radarr", State::Wired),
        ]
    );
    let stopped: Vec<&str> = settled
        .stopped
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    let unstopped: Vec<&str> = settled
        .unstopped
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    assert_eq!((stopped, unstopped), (vec!["trackarr"], vec!["trackarr"]));
}

/// A part a pass could not check who holds, left as lemonfiber's record says, is said as a
/// later pass found it where that pass answered: stopped, say, once found open; and kept
/// where the later pass did not answer either.
#[test]
fn a_part_a_later_pass_stopped_is_said_stopped_not_unchecked() {
    let unsure = one(
        "Trackarr claimed",
        State::Failed {
            detail: "who holds Trackarr could not be checked, so it is left as lemonfiber's \
                     record says, held by lemonfiber: it did not answer"
                .to_owned(),
        },
    );
    let stopped = one(
        "Trackarr claimed",
        State::Failed {
            detail: "Trackarr answers that anybody may still take it, so lemonfiber stopped it \
                     again"
                .to_owned(),
        },
    );

    let found = retried(passed(vec![unsure.clone()]), &passed(vec![stopped.clone()]));
    let unanswering = retried(
        passed(vec![unsure.clone()]),
        &passed(vec![silent("Trackarr claimed")]),
    );

    assert_eq!(found.wirings, [stopped]);
    assert_eq!(unanswering.wirings, [unsure]);
}

/// What a later pass took away is reported beside what the first came to, once however often
/// it is told.
#[test]
fn what_a_later_pass_took_away_is_reported() {
    let gone = || one("The monitor of sonarr", State::TakenBack);
    let first = passed(vec![silent("The outside watcher's monitors")]);
    let later = passed(vec![
        one("The outside watcher's monitors", State::Wired),
        gone(),
    ]);

    let reported = retried(first, &later);
    let again = retried(reported.clone(), &later);

    assert_eq!(
        reported.wirings,
        [one("The outside watcher's monitors", State::Wired), gone()]
    );
    assert_eq!(again.wirings, reported.wirings);
}

/// A key said to be left open is as a later pass found it, which may have had it revoked.
#[test]
fn a_key_left_open_is_reported_as_the_later_pass_found_it() {
    let open = one(
        "key",
        State::Failed {
            detail: format!("1 of the 1 {}", crate::app_keys::OPEN),
        },
    );
    let failed = one(
        "other",
        State::Failed {
            detail: "no".to_owned(),
        },
    );
    let first = passed(vec![open, failed.clone()]);
    let later = passed(vec![one("key", State::Wired), one("other", State::Wired)]);

    assert_eq!(
        super::retried(first, &later).wirings,
        vec![one("key", State::Wired), failed]
    );
}

/// An envelope handed over while a media server did not list its keys is reported as a later
/// pass, which found it answering, left it.
#[test]
fn a_key_list_unread_at_first_is_reported_as_a_later_pass_found_it() {
    let envelope = |state| one("The stream guard's envelope", state);
    let unread = envelope(State::Skipped {
        reason: super::super::enveloping::UNLISTED.to_owned(),
    });
    let first = passed(vec![unread, silent("Bazarr into Radarr")]);
    let later = passed(vec![envelope(State::Wired)]);
    assert_eq!(
        retried(first, &later).wirings,
        vec![envelope(State::Wired), silent("Bazarr into Radarr")]
    );
}
