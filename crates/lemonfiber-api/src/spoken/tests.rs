use axum::body::to_bytes;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use lemonfiber_error::codes::play::SERVER_SILENT;
use lemonfiber_error::household::Words;
use lemonfiber_error::{Problem, Remedy};
use lemonfiber_fixtures::unhoused::unhoused;

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{Disturbances, RunHealth, RunReport, ScheduledService, StatusReport};

use super::{for_audience, refused, Audience, Refused};
use crate::admission::Caller;

/// What the operator is told when the media server did not answer.
fn silent() -> Problem {
    Problem::new(
        SERVER_SILENT,
        "The media server did not answer",
        "Jellyfin at 172.18.0.4:8096 refused the connection.",
        Remedy::new("Check the media server with lemonfiber status"),
    )
    .with_detail("connection refused")
}

/// The body of `response`, as text.
async fn body(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// A member's session and a key acting as one are the household; everybody else is not.
#[test]
fn a_member_is_answered_as_the_household_and_the_operator_as_the_operator() {
    assert_eq!(
        Audience::of(&Caller::Member("a7f3".to_owned())),
        Audience::Household
    );
    assert_eq!(Audience::of(&Caller::Operator), Audience::Operator);
    assert_eq!(Audience::of(&Caller::Machine), Audience::Operator);
}

/// A refusal reaches a member with the household's words and none of the operator's,
/// at the status and with the headers it was answered with.
#[tokio::test]
async fn a_refusal_reaches_a_member_in_the_households_words() {
    let mut answered = refused(StatusCode::BAD_GATEWAY, silent());
    answered
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
    let spoken = for_audience(Audience::Household, answered);
    assert_eq!(spoken.status(), StatusCode::BAD_GATEWAY);
    assert_eq!(
        spoken.headers().get(header::RETRY_AFTER),
        Some(&HeaderValue::from_static("5"))
    );
    let text = body(spoken).await;
    let words = Words::of(SERVER_SILENT);
    assert!(text.contains("PLAY-5"), "{text}");
    assert!(text.contains(words.said), "{text}");
    assert!(text.contains(words.remedy), "{text}");
    for operators in [
        "Jellyfin",
        "172.18.0.4",
        "connection refused",
        "lemonfiber status",
    ] {
        assert!(
            !text.contains(operators),
            "a member was shown {operators:?}: {text}"
        );
    }
    let envelope: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    for said in ["summary", "meaning"] {
        let sentence = envelope
            .pointer(&format!("/data/{said}"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert_eq!(unhoused(sentence), None, "{sentence}");
    }
}

/// The operator is answered with every word the core said.
#[tokio::test]
async fn a_refusal_reaches_the_operator_as_it_was_said() {
    let text = body(for_audience(
        Audience::Operator,
        refused(StatusCode::BAD_GATEWAY, silent()),
    ))
    .await;
    assert!(text.contains("Jellyfin at 172.18.0.4:8096"), "{text}");
    assert!(text.contains("connection refused"), "{text}");
}

/// A response carrying no refusal is left as it is, whoever it reaches.
#[tokio::test]
async fn an_answer_that_is_no_refusal_is_left_as_it_is() {
    let answered = crate::serve::answered("{\"kind\":\"held\"}".to_owned());
    let spoken = for_audience(Audience::Household, answered);
    assert!(spoken.extensions().get::<Refused>().is_none());
    assert_eq!(body(spoken).await, "{\"kind\":\"held\"}");
}

/// A run that exited non-zero, with the line it wrote last.
fn a_failed_run() -> lemonfiber_core::scheduled::kept::ScheduledRun {
    lemonfiber_core::scheduled::kept::ScheduledRun {
        started: lemonfiber_core::instant::Instant::from_seconds(1_759_400_000),
        ended: lemonfiber_core::instant::Instant::from_seconds(1_759_400_042),
        exit: Some(1),
        log: vec!["sync failed".to_owned()],
    }
}

/// What a status read and a run answer, each carrying a run that wrote a line.
fn logged() -> [Outcome; 2] {
    let last = a_failed_run();
    [
        Outcome::Status(StatusReport {
            forms: Vec::new(),
            active_forms: Vec::new(),
            filtered: Vec::new(),
            condition: lemonfiber_core::docker::Condition::Inactive,
            undeclared: Vec::new(),
            services: Vec::new(),
            since_restore: None,
            owed: Vec::new(),
            disturbs: Disturbances::all(lemonfiber_core::app::PATIENCE),
            waiting: Vec::new(),
            marked: Vec::new(),
            nonconforming: Vec::new(),
            low: Vec::new(),
            scheduled: vec![ScheduledService {
                id: "configarr".to_owned(),
                name: "Configarr".to_owned(),
                running: false,
                fired: true,
                health: RunHealth::of(Some(&last)),
                last: Some(last.clone()),
                skipped: 0,
            }],
        }),
        Outcome::Ran(RunReport {
            service: "configarr".to_owned(),
            rehearsed: false,
            due: true,
            ran: Some(last),
            skipped: 0,
            held: None,
        }),
    ]
}

/// The lines each run in `outcome` wrote.
fn lines(outcome: &Outcome) -> Vec<String> {
    match outcome {
        Outcome::Status(report) => report
            .scheduled
            .iter()
            .filter_map(|one| one.last.as_ref())
            .flat_map(|run| run.log.clone())
            .collect(),
        Outcome::Ran(report) => report.ran.iter().flat_map(|run| run.log.clone()).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn what_a_run_wrote_reaches_the_operator_alone() {
    let read = lemonfiber_core::keys::Scope::Read;
    let key = Caller::Key(crate::admission::Keyed {
        name: "home-assistant".to_owned(),
        scope: read,
    });
    assert_eq!(Audience::of(&key), Audience::Key);
    for outcome in logged() {
        assert_eq!(
            lines(&Audience::Operator.outcome(outcome.clone()).outcome),
            ["sync failed"]
        );
        let keyed = Audience::Key.outcome(outcome.clone()).outcome;
        assert!(lines(&keyed).is_empty());
        let housed = Audience::Household.outcome(outcome).outcome;
        assert!(lines(&housed).is_empty());
    }
}

/// A refusal whose code says how long to wait carries `Retry-After`, and one that says
/// nothing carries none.
#[test]
fn a_refusal_carries_retry_after_only_where_its_code_declares_a_wait() {
    let waits = refused(
        StatusCode::SERVICE_UNAVAILABLE,
        Problem::new(
            lemonfiber_error::codes::wish::NOT_CHECKED,
            "Not checked.",
            "Not checked.",
            Remedy::new("Try again."),
        ),
    );
    let silent = refused(StatusCode::BAD_GATEWAY, silent());

    assert_eq!(
        waits
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|seconds| seconds.to_str().ok()),
        Some("5")
    );
    assert!(silent.headers().get(header::RETRY_AFTER).is_none());
}

/// A status read and a reading of what is installed, each carrying one mark on a service
/// left running, with the proof that did not hold and why it could not be stopped.
fn marked() -> [Outcome; 2] {
    let mark = serde_json::json!({
        "service": "tunnel",
        "stands": { "is": "running", "because": "the container engine would not stop it: busy" },
        "proofs": [{
            "proof": "answers",
            "establishes": "it answers",
            "of": "tunnel",
            "came_to": { "outcome": "failed", "faults": ["answered 401"] }
        }]
    });
    let installed: Result<lemonfiber_core::plugin::Installed, _> =
        serde_json::from_value(serde_json::json!({
            "plugin": "guard",
            "version": "1.0.0",
            "services": [],
            "marked": [mark.clone()]
        }));
    let marks: Vec<lemonfiber_core::plugin::Mark> =
        serde_json::from_value(serde_json::json!([mark])).unwrap_or_default();
    [
        Outcome::Status(StatusReport {
            forms: Vec::new(),
            active_forms: Vec::new(),
            filtered: Vec::new(),
            condition: lemonfiber_core::docker::Condition::Inactive,
            undeclared: Vec::new(),
            services: Vec::new(),
            since_restore: None,
            owed: Vec::new(),
            disturbs: Disturbances::all(lemonfiber_core::app::PATIENCE),
            waiting: Vec::new(),
            marked: marks,
            nonconforming: Vec::new(),
            low: Vec::new(),
            scheduled: Vec::new(),
        }),
        Outcome::Plugins(lemonfiber_core::plugin::Installs {
            installed: installed.into_iter().collect(),
            ..lemonfiber_core::plugin::Installs::default()
        }),
    ]
}

/// The marks `outcome` carries, as its JSON says them.
fn marks(outcome: &Outcome) -> serde_json::Value {
    let marks = match outcome {
        Outcome::Status(report) => report.marked.clone(),
        Outcome::Plugins(installs) => installs
            .installed
            .iter()
            .flat_map(|one| one.marked.clone())
            .collect(),
        _ => Vec::new(),
    };
    serde_json::to_value(marks).unwrap_or_default()
}

#[test]
fn a_marks_proofs_and_why_its_service_runs_reach_the_operator_alone() {
    let key = |scope| {
        Caller::Key(crate::admission::Keyed {
            name: "home-assistant".to_owned(),
            scope,
        })
    };
    let undetailed = serde_json::json!([{ "service": "tunnel", "stands": { "is": "running" } }]);
    for outcome in marked() {
        let detailed = marks(&outcome);
        assert_eq!(
            detailed.pointer("/0/proofs/0/proof"),
            Some(&serde_json::json!("answers"))
        );
        assert_eq!(
            detailed.pointer("/0/stands/because"),
            Some(&serde_json::json!(
                "the container engine would not stop it: busy"
            ))
        );
        for caller in [Caller::Machine, Caller::Operator] {
            let told = Audience::of(&caller).outcome(outcome.clone()).outcome;
            assert_eq!(marks(&told), detailed, "{caller:?}");
        }
        for caller in [
            key(lemonfiber_core::keys::Scope::Read),
            key(lemonfiber_core::keys::Scope::Act),
            key(lemonfiber_core::keys::Scope::Member {
                id: "ana".to_owned(),
                name: "Ana".to_owned(),
            }),
            Caller::Member("ana".to_owned()),
        ] {
            let told = Audience::of(&caller).outcome(outcome.clone()).outcome;
            assert_eq!(marks(&told), undetailed, "{caller:?}");
        }
    }
}

/// **A start refused because a service never settled quotes that service to the operator
/// alone**: a key is told the rest of the refusal, the problem that led to it included, and a
/// member the household's words.
#[test]
fn what_a_service_that_never_settled_wrote_reaches_the_operator_alone() {
    use lemonfiber_error::codes::life::NEVER_SETTLED;
    let quoting = Problem::new(NEVER_SETTLED, "late", "late", Remedy::new("wait"))
        .quoting(["a line it wrote".to_owned()]);
    let mut led_to = silent();
    led_to.cause = Some(Box::new(quoting.clone()));

    assert_eq!(Audience::Operator.problem(&quoting), quoting);
    let keys = Audience::Key.problem(&quoting);
    assert_eq!(
        (keys.code, keys.summary, keys.detail),
        (NEVER_SETTLED, "late".to_owned(), None)
    );
    assert_eq!(Audience::Household.problem(&quoting).detail, None);

    let keys = Audience::Key.problem(&led_to);
    assert_eq!(keys.detail, led_to.detail);
    assert_eq!(
        keys.cause.and_then(|cause| cause.detail_to_the_operator()),
        None
    );
}

/// **A refusal that quotes a service among its reasons quotes it to the operator alone**: a
/// key keeps every reason up to the lines.
#[test]
fn a_refusal_that_quotes_a_service_is_cut_for_a_key() {
    use lemonfiber_error::codes::life::{UNCLAIMED_RUNNING, UNCLAIMED_STOPPED};
    for code in [UNCLAIMED_STOPPED, UNCLAIMED_RUNNING] {
        let quoting = Problem::new(code, "unclaimed", "unclaimed", Remedy::new("start it"))
            .with_detail("it did not become healthy")
            .quoting(["server: a line it wrote".to_owned()]);

        assert_eq!(Audience::Operator.problem(&quoting), quoting);
        assert_eq!(
            quoting.detail_to_the_operator().as_deref(),
            Some("it did not become healthy\nserver: a line it wrote")
        );
        assert_eq!(
            Audience::Key
                .problem(&quoting)
                .detail_to_the_operator()
                .as_deref(),
            Some("it did not become healthy")
        );
        assert_eq!(Audience::Household.problem(&quoting).detail, None);
    }
}
