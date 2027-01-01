use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{CHECK, Shut, Standing, WITHIN, WayIn, WayInCheck};
use crate::docker::State;
use crate::doctor::{Category, Check as _, Finding, Verdict};
use crate::error::codes::library::SHUT_OUT;
use crate::ports::http::Unreachable;

fn way(guard: State, server: State) -> WayIn {
    let standing = |id: &str, name: &str, state| Standing {
        id: id.to_owned(),
        name: name.to_owned(),
        state,
    };
    WayIn {
        guard: Some(standing("guard", "The guard", guard)),
        server: standing("library", "The library", server),
        port: 8096,
    }
}

async fn found(http: &Arc<Fake>, way: Result<WayIn, String>) -> Finding {
    let found = WayInCheck::new(Arc::clone(http) as Arc<_>, way).run().await;
    let [finding] = found.as_slice() else {
        unreachable!("one finding: {found:?}");
    };
    assert_eq!(finding.check, CHECK);
    finding.clone()
}

fn answering(status: u16) -> Arc<Fake> {
    Fake::by_path(vec![("/", Answer::reply(status, ""))])
}

#[tokio::test]
async fn the_media_servers_page_is_asked_for_through_the_guard_presenting_nothing() {
    for status in [200, 302, 401, 404, 500] {
        let http = answering(status);
        let finding = found(&http, Ok(way(State::Healthy, State::Healthy))).await;
        assert!(
            matches!(finding.verdict, Verdict::Pass { .. }),
            "{status}: {finding:?}"
        );
        let requests = http.requests();
        let [asked] = requests.as_slice() else {
            unreachable!("one request: {requests:?}");
        };
        assert_eq!(asked.url, "http://127.0.0.1:8096/");
        assert!(asked.headers.is_empty());
    }
}

#[tokio::test]
async fn a_household_kept_out_is_a_failure_naming_the_media_server_and_the_way_out() {
    for (status, first) in [
        (502, "lemonfiber up"),
        (503, "lemonfiber seed"),
        (504, "lemonfiber logs library"),
    ] {
        let up = way(State::Running, State::Unhealthy);
        let finding = found(&answering(status), Ok(up)).await;
        let Verdict::Fail(problem) = &finding.verdict else {
            unreachable!("{status}: {finding:?}");
        };
        assert_eq!(problem.code, SHUT_OUT);
        assert_eq!(problem.summary, "Your household cannot reach The library");
        assert_eq!(finding.service.as_deref(), Some("library"));
        let commands: Vec<&str> = problem
            .remedies
            .iter()
            .filter_map(|remedy| remedy.detail.as_deref())
            .collect();
        assert_eq!(commands.first(), Some(&first), "{status}");
        assert_eq!(commands.len(), 2, "{status}: {commands:?}");
    }
}

#[tokio::test]
async fn a_guard_nothing_answers_at_keeps_the_household_out() {
    let up = way(State::Running, State::Healthy);
    let shut = up.shut(Fake::by_path(Vec::new()).as_ref(), WITHIN).await;
    assert!(matches!(shut, Some(Shut::Silent(_))), "{shut:?}");
    let said = up.problem(&Shut::Silent("refused".to_owned())).detail;
    assert_eq!(
        said.as_deref(),
        Some("nothing answers at The guard's port 8096: refused")
    );
}

#[tokio::test]
async fn a_service_not_up_yet_is_said_and_nothing_is_asked() {
    for (guard, server, said) in [
        (
            State::Starting,
            State::Healthy,
            "The guard is still starting",
        ),
        (
            State::Running,
            State::Starting,
            "The library is still starting",
        ),
        (State::Running, State::Absent, "The library is not running"),
        (State::Stopped, State::Healthy, "The guard is not running"),
    ] {
        let http = answering(502);
        let finding = found(&http, Ok(way(guard, server))).await;
        let Verdict::Skipped { reason } = &finding.verdict else {
            unreachable!("{finding:?}");
        };
        assert!(reason.starts_with(said), "{reason}");
        assert_eq!(way(guard, server).shut(http.as_ref(), WITHIN).await, None);
        assert!(http.requests().is_empty());
    }
}

#[tokio::test]
async fn a_stack_with_no_way_in_says_so() {
    let finding = found(&answering(200), Err("nothing guards it".to_owned())).await;
    assert!(
        matches!(&finding.verdict, Verdict::Skipped { reason } if reason == "nothing guards it")
    );
    assert_eq!(finding.service, None);
}

/// A media server that lets the household in itself is asked at its own port, whatever it
/// answers is its own answer, and one that does not answer is what keeps them out.
#[tokio::test]
async fn a_media_server_open_to_the_household_is_asked_itself() {
    let open = |state| WayIn {
        guard: None,
        port: 4533,
        ..way(State::Absent, state)
    };
    assert_eq!(open(State::Healthy).asked_at(), "library");
    for status in [200, 401, 502, 503, 504] {
        let http = answering(status);
        let finding = found(&http, Ok(open(State::Healthy))).await;
        assert!(
            matches!(&finding.verdict, Verdict::Pass { note: Some(note) } if note == "The library answers"),
            "{status}: {finding:?}"
        );
        let asked = http.requests();
        assert_eq!(
            asked.first().map(|one| one.url.as_str()),
            Some("http://127.0.0.1:4533/")
        );
    }

    let silent = Fake::by_path(Vec::new());
    let finding = found(&silent, Ok(open(State::Running))).await;
    let Verdict::Fail(problem) = &finding.verdict else {
        unreachable!("{finding:?}");
    };
    assert_eq!(problem.code, SHUT_OUT);
    let said = [Shut::Unanswered, Shut::Silent("refused".to_owned())]
        .map(|shut| open(State::Running).problem(&shut).detail);
    assert_eq!(
        said,
        [
            Some("The library did not answer in time".to_owned()),
            Some("nothing answers at The library's port 4533: refused".to_owned())
        ]
    );

    let waiting = found(&answering(200), Ok(open(State::Starting))).await;
    assert!(matches!(waiting.verdict, Verdict::Skipped { .. }));
}

/// A guard that takes the asking and never answers keeps the household out, and is told
/// apart from one that says the media server did not answer it, as is a connection the wait
/// ran out on.
#[tokio::test(start_paused = true)]
async fn a_guard_that_never_answers_keeps_the_household_out() {
    let up = way(State::Running, State::Healthy);
    let unconnected = Fake::handing(|asked| {
        let late = Unreachable {
            timed_out: true,
            ..Unreachable::once(&asked.url, "operation timed out")
        };
        Box::pin(async move { Err(late) })
    });
    for hanging in [Fake::late(), unconnected] {
        let shut = up.shut(hanging.as_ref(), WITHIN).await;
        assert_eq!(shut, Some(Shut::Late));
    }
    assert_eq!(
        up.shut(answering(504).as_ref(), WITHIN).await,
        Some(Shut::Unanswered)
    );
    for shut in [Shut::Late, Shut::Unanswered] {
        assert_eq!(
            up.problem(&shut).detail.as_deref(),
            Some("The library did not answer through The guard in time")
        );
    }
}

#[test]
fn it_is_a_services_check() {
    let check = WayInCheck::new(answering(200), Err(String::new()));
    assert_eq!(check.category(), Category::Services);
}
