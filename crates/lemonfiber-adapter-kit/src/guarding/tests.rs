use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use lemonfiber_contract::capabilities;
use lemonfiber_contract::carrying::carries_a_secret;
use lemonfiber_contract::wire::{Kind, UNREPEATED};
use lemonfiber_contract::{Refusal, Served};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::passwords::a_password;
use lemonfiber_ports::http::{Method, Request as Sent, Response};
use lemonfiber_ports::service::{Closed, ClosedBy, Failure};
use serde::Deserialize;
use tower::ServiceExt as _;

use super::{guarded, left_out, own, sentence, unquoted, Part};
use crate::endpoint::{describe, form_encoded, Endpoint};
use crate::shared::Unshared;
use crate::tests::{statement, KEY};
use crate::Kit;

const LOCKED: &str = "Configuration locked";

fn endpoint() -> Endpoint {
    Endpoint::new(Fake::silent(), "http://upstream", "upstream")
}

/// What the kit answers `operation` of `capability`, asked with `body`, where the adapter fails
/// with the failure `failing` makes of what it was asked with.
async fn answered(
    capability: &'static str,
    operation: &str,
    body: &str,
    failing: fn(&str) -> Failure,
) -> (StatusCode, String) {
    let served = Served::new(capability, 1, move |_, asked| {
        Box::pin(async move { Err(Refusal::from(&failing(&String::from_utf8_lossy(&asked)))) })
    });
    let asking = Request::builder()
        .method("POST")
        .uri(format!("/lemonfiber/{capability}/v1/{operation}"))
        .header("authorization", format!("Bearer {KEY}"))
        .body(Body::from(body.to_owned()))
        .unwrap_or_default();
    let Ok(response) = Kit::new(KEY, statement())
        .serving(served)
        .router()
        .oneshot(asking)
        .await;
    let status = response.status();
    let said = to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    (status, said)
}

fn replied(asked: &str) -> Response {
    Response {
        status: 500,
        headers: Vec::new(),
        body: format!("could not save {asked}"),
    }
}

/// An account locked at the upstream, which `opens` opens.
fn closed(opens: String) -> Failure {
    Failure::Closed {
        service: "upstream".to_owned(),
        closed: Closed {
            by: ClosedBy::Locked,
            until: None,
            opens,
        },
    }
}

/// Each way an adapter may make a failure of what its upstream said.
const FAILING: [fn(&str) -> Failure; 6] = [
    |asked| closed(asked.to_owned()),
    |asked| endpoint().refusal(&replied(asked)),
    |asked| endpoint().refused(&describe(&replied(asked))),
    |asked| endpoint().refused(&format!("it answered: {asked}")),
    |asked| Failure::Disallowed {
        service: "upstream".to_owned(),
        detail: asked.to_owned(),
    },
    |asked| Failure::Unsupported {
        service: "upstream".to_owned(),
        detail: asked.to_owned(),
        behind: None,
    },
];

#[tokio::test]
async fn no_operation_carrying_a_secret_repeats_what_its_upstream_said() {
    let word = a_password();
    let encoded = form_encoded(&[("password", &word)]);
    let cut: String = word.chars().take(word.chars().count() / 2).collect();
    let carrying: Vec<(&str, &str)> = capabilities::all()
        .into_iter()
        .flat_map(|capability| capability.operations)
        .map(|operation| (operation.capability, operation.name))
        .filter(|(capability, operation)| carries_a_secret(capability, operation))
        .collect();
    assert!(carrying.contains(&("download.usenet", "set_provider")));
    for (capability, operation) in carrying {
        for failing in FAILING {
            for said in [&word, &encoded, &cut] {
                let (status, answer) = answered(capability, operation, said, failing).await;
                assert!(!status.is_success(), "{capability} {operation}");
                assert!(
                    !answer.contains(said.as_str()),
                    "{capability} {operation}: {answer}"
                );
                assert!(
                    answer.contains(r#""own_words":true"#),
                    "{capability} {operation}: {answer}"
                );
            }
        }
    }
}

#[tokio::test]
async fn an_operation_carrying_none_says_what_its_upstream_said() {
    let (_, answer) = answered(
        "download.usenet",
        "transfers",
        "the queue is gone",
        |asked| endpoint().refusal(&replied(asked)),
    )
    .await;
    assert!(answer.contains("the queue is gone"), "{answer}");
    assert!(!answer.contains("own_words"), "{answer}");
}

#[tokio::test]
async fn a_reason_the_adapter_knows_is_said_and_any_other_is_left_out() {
    let failing: fn(&str) -> Failure =
        |asked| endpoint().refused_for("the account could not be set", asked, &[LOCKED]);
    let (_, known) = answered("download.usenet", "set_provider", LOCKED, failing).await;
    assert!(
        known.contains("the account could not be set: Configuration locked"),
        "{known}"
    );
    let word = a_password();
    let (_, unknown) = answered("download.usenet", "set_provider", &word, failing).await;
    assert!(
        unknown.contains("the account could not be set") && unknown.contains(UNREPEATED),
        "{unknown}"
    );
    assert!(!unknown.contains(&word), "{unknown}");
}

#[tokio::test]
async fn a_sentence_of_the_adapter_s_own_is_kept() {
    let (_, answer) = answered("owner.claim", "claim", "", |_| {
        endpoint().refused_itself("the upstream is claimed already")
    })
    .await;
    assert!(
        answer.contains("the upstream is claimed already"),
        "{answer}"
    );
}

/// What opens a closed account is kept where the adapter wrote it, and of any other only that the
/// account is closed, and by what.
#[tokio::test]
async fn what_opens_a_closed_account_is_said_in_the_adapters_own_words_alone() {
    let by_the_adapter: fn(&str) -> Failure = |_| closed(own("Switch it on under Users"));
    let by_the_upstream: fn(&str) -> Failure = |asked| closed(asked.to_owned());
    for (failing, kept) in [(by_the_adapter, true), (by_the_upstream, false)] {
        let said = "Switch it on under Users";
        let (_, answer) =
            answered("identity.source", "replace_admin_password", said, failing).await;
        assert_eq!(answer.contains(said), kept, "{answer}");
        assert!(answer.contains(r#""by":"locked""#), "{answer}");

        let outside = unquoted(async { Err::<(), _>(failing(said)) }).await;
        assert!(
            matches!(&outside, Err(Failure::Closed { closed, .. }) if closed.opens.is_empty() != kept),
            "{outside:?}"
        );
    }
}

#[tokio::test]
async fn a_failure_that_quotes_nothing_is_kept_as_it_is() {
    let kept = guarded("claim", b"", async {
        Err(Refusal::unknown_operation("claim"))
    })
    .await;
    assert_eq!(
        kept.err(),
        Some(Refusal::unknown_operation("claim").in_its_own_words())
    );
    let quoting = guarded("claim", b"", async {
        Err(Refusal::new(Kind::NotAsked, "invalid type: \"word\""))
    });
    assert_eq!(
        quoting.await.err().map(|refusal| refusal.detail),
        Some(UNREPEATED.to_owned())
    );
}

#[test]
fn a_sentence_said_outside_any_operation_is_itself() {
    assert_eq!(own(LOCKED), LOCKED);
}

#[derive(Debug, Deserialize)]
struct Nothing {}

#[tokio::test]
async fn an_answer_that_did_not_read_names_where_and_quotes_nothing() {
    let (_, answer) = answered("download.usenet", "set_provider", "a word", |asked| {
        let response = Response {
            status: 200,
            headers: Vec::new(),
            body: asked.to_owned(),
        };
        let read: Result<Nothing, Failure> = endpoint().decode(&response, "the answer");
        read.err().unwrap_or_else(|| endpoint().unauthorised())
    })
    .await;
    assert!(
        answer.contains("line 1") && !answer.contains("a word"),
        "{answer}"
    );
}

#[tokio::test]
async fn a_request_carrying_a_secret_is_answered_without_what_a_refusal_of_it_said() {
    let asked = Sent {
        method: Method::Post,
        url: "http://upstream/login".to_owned(),
        headers: Vec::new(),
        body: Some("the word".to_owned()),
        pinned: None,
        deadline: None,
    };
    for (status, left) in [(401, ""), (500, ""), (200, "the word")] {
        let http = Fake::always(Answer::reply(status, "the word"));
        let handing = Endpoint::new(http, "http://upstream", "upstream");
        let came = handing.hand(&asked).await;
        assert_eq!(
            came.ok().map(|response| response.body),
            Some(left.to_owned())
        );
    }
}

#[tokio::test]
async fn what_goes_to_the_adapter_s_log_quotes_no_upstream() {
    for failing in FAILING {
        let failure = unquoted(async { Err::<(), Failure>(failing("a title somebody played")) });
        let said = failure.await.err().map(|failure| failure.to_string());
        assert!(
            said.as_ref()
                .is_some_and(|said| said.contains(UNREPEATED) && !said.contains("a title")),
            "{said:?}"
        );
    }
    let kept = unquoted(async { Err::<(), Failure>(endpoint().refused_itself(LOCKED)) }).await;
    assert!(matches!(kept, Err(Failure::Refused { detail, .. }) if detail == LOCKED));
}

#[test]
fn a_reason_left_out_is_noted_by_its_operation() {
    assert_eq!(
        left_out("owner.claim", "claim", 3),
        "a reason was left out at owner.claim claim (3 since the adapter started)"
    );
}

#[tokio::test]
async fn a_sentence_that_goes_on_with_a_failure_keeps_its_own_reasons_and_no_upstream_s() {
    let word = a_password();
    let quoting: [fn(&str) -> Failure; 3] = [
        |asked| endpoint().refused_after("nothing was changed", &endpoint().refused(asked)),
        |asked| {
            let deeper = endpoint().refused_after("the reset failed", &endpoint().refused(asked));
            endpoint().refused_after("nothing was changed", &deeper)
        },
        |asked| {
            let deeper =
                endpoint().refused_after("the reset failed", &endpoint().refusal(&replied(asked)));
            endpoint().refused_after("nothing was changed", &deeper)
        },
    ];
    for failing in quoting {
        let (_, answer) = answered("identity.source", "reset", &word, failing).await;
        assert!(!answer.contains(&word), "{answer}");
        assert!(
            answer.contains("nothing was changed") && answer.contains(UNREPEATED),
            "{answer}"
        );
    }
    let (_, own) = answered("identity.source", "reset", &word, |_| {
        let deeper = endpoint().refused_after(
            "the reset failed",
            &endpoint().refused_itself("the account is locked"),
        );
        endpoint().refused_after("nothing was changed", &deeper)
    })
    .await;
    assert!(
        own.contains("nothing was changed: the reset failed: the account is locked"),
        "{own}"
    );
    let (_, worded) = answered("identity.source", "reset", &word, |_| {
        endpoint().refused_after("nothing was changed", &endpoint().unauthorised())
    })
    .await;
    assert!(
        worded.contains("nothing was changed: upstream rejected the credential"),
        "{worded}"
    );
}

#[tokio::test]
async fn an_error_on_the_adapter_s_own_machine_is_told_by_its_kind() {
    let (_, answer) = answered("identity.source", "invite", "", |_| {
        let why = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "/config/a-name");
        endpoint().refused_by_the_machine("the note could not be kept", &why)
    })
    .await;
    assert!(
        answer.contains("the note could not be kept: permission denied"),
        "{answer}"
    );
    assert!(!answer.contains("a-name"), "{answer}");
}

#[tokio::test]
async fn a_sentence_of_several_parts_written_into_the_adapter_is_kept() {
    let (_, answer) = answered("identity.source", "invite", "", |_| {
        endpoint().refused_in_parts(&["another ", "Upstream", " answers here"])
    })
    .await;
    assert!(answer.contains("another Upstream answers here"), "{answer}");
}

#[test]
fn a_sentence_outside_any_guard_goes_on_with_whatever_the_failure_holds() {
    let failure = endpoint().refused_after("it stopped", &endpoint().refused("the queue is gone"));
    assert!(
        matches!(failure, Failure::Refused { detail, .. } if detail == "it stopped: the queue is gone")
    );
}

#[tokio::test]
async fn a_name_an_operation_was_asked_with_is_said_and_any_other_is_left_out() {
    let failing: fn(&str) -> Failure = |_| {
        endpoint().refused_saying(&[
            Part::Own("not taken over: "),
            Part::Asked("Films"),
            Part::Own(" and "),
            Part::Asked("a word"),
            Part::Own(" on "),
            Part::Number(8081),
        ])
    };
    let body = serde_json::json!({ "clients": [{ "name": "Films", "password": "a word" }] });
    let (_, answer) = answered(
        "release.announce",
        "use_destinations",
        &body.to_string(),
        failing,
    )
    .await;
    let said = r#"not taken over: \"Films\" and (a name left out) on 8081"#;
    assert!(answer.contains(said), "{answer}");
}

#[tokio::test]
async fn a_name_that_repeats_another_field_is_left_out() {
    let failing: fn(&str) -> Failure =
        |_| endpoint().refused_saying(&[Part::Asked("my long word")]);
    for (password, is_said) in [
        ("my long word", false),
        ("long word", false),
        ("word", true),
    ] {
        let body = serde_json::json!({ "name": "my long word", "password": password }).to_string();
        let (_, answer) = answered("release.announce", "use_destinations", &body, failing).await;
        assert_eq!(answer.contains("my long word"), is_said, "{answer}");
        assert_eq!(answer.contains("(a name left out)"), !is_said, "{answer}");
    }
}

#[tokio::test]
async fn a_name_that_is_its_protocol_too_is_said() {
    let failing: fn(&str) -> Failure = |_| endpoint().refused_saying(&[Part::Asked("nzbget")]);
    let body = r#"{"clients":[{"name":"nzbget","protocol":"nzbget","password":"a word"}]}"#;
    let (_, answer) = answered("release.announce", "use_destinations", body, failing).await;
    assert!(answer.contains(r#"\"nzbget\""#), "{answer}");
}

#[tokio::test]
async fn a_folder_an_operation_was_asked_with_is_said() {
    let failing: fn(&str) -> Failure = |_| {
        endpoint().refused_saying(&[
            Part::Own("no root folder at "),
            Part::Asked("/data/media/series"),
        ])
    };
    let body = r#"{"root_folder":"/data/media/series","sort":"series"}"#;
    let (_, answer) = answered("request.intake", "add_fulfilment_target", body, failing).await;
    assert!(answer.contains(r#"at \"/data/media/series\""#), "{answer}");
}

#[tokio::test]
async fn a_sentence_is_kept_in_a_failure_of_any_kind() {
    let failing: fn(&str) -> Failure = |_| Failure::Disallowed {
        service: "upstream".to_owned(),
        detail: sentence(&[Part::Own("keep it as mine-"), Part::Number(2)]),
    };
    let (_, answer) = answered("proxy.front", "apply", "{}", failing).await;
    assert!(answer.contains("keep it as mine-2"), "{answer}");
}

#[test]
fn a_file_that_was_not_shared_is_named_as_the_adapter_names_it_and_no_other_way() {
    let word = a_password();
    let failed = Unshared::Failed(word.clone(), "permission denied".to_owned());
    for (why, reason) in [
        (Unshared::Named(word.clone()), "is not one plain file name"),
        (
            Unshared::Linked(word.clone()),
            "is a link or not a plain file",
        ),
        (Unshared::Large(word.clone()), "is larger than"),
        (failed, "could not be reached: permission denied"),
    ] {
        let said = sentence(&[Part::Unshared("routes.toml", &why)]);
        assert!(said.starts_with(&format!("routes.toml {reason}")), "{said}");
        assert!(!said.contains(&word), "{said}");
    }
}

/// What the kit answers an operation a secret crosses in, served as `served` does.
async fn ended(served: Served) -> String {
    let asking = Request::builder()
        .method("POST")
        .uri("/lemonfiber/download.usenet/v1/set_provider")
        .header("authorization", format!("Bearer {KEY}"))
        .body(Body::from("{}"))
        .unwrap_or_default();
    let Ok(response) = Kit::new(KEY, statement())
        .serving(served)
        .router()
        .oneshot(asking)
        .await;
    to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

#[tokio::test(start_paused = true)]
async fn an_operation_carrying_a_secret_that_never_ends_says_that_it_was_dropped() {
    let never = Served::new(
        "download.usenet",
        1,
        |_, _| Box::pin(std::future::pending()),
    );
    let answer = ended(never).await;
    assert!(
        answer.contains("the adapter dropped it, since it did not end in time")
            && answer.contains(r#""own_words":true"#),
        "{answer}"
    );
}

#[tokio::test]
async fn an_operation_carrying_a_secret_the_adapter_stops_at_says_so() {
    let stopping = Served::new("download.usenet", 1, |_, _| {
        Box::pin(async { unreachable!("the adapter stops here") })
    });
    let answer = ended(stopping).await;
    assert!(
        answer.contains("the adapter stopped at it before it could answer")
            && answer.contains(r#""own_words":true"#),
        "{answer}"
    );
}

#[test]
fn a_name_is_said_as_it_is_where_no_secret_crosses() {
    assert_eq!(sentence(&[Part::Asked("Films")]), "\"Films\"");
}
