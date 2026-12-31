use lemonfiber_ports::service::{Applied, Closed, ClosedBy, Failure};
use lemonfiber_ports::Instant;

use super::{answered, asked, Answer, Kind, Refusal};

/// An account closed, it is not told by what, `until` then.
fn closed(until: Option<Instant>) -> Closed {
    Closed {
        by: ClosedBy::NotTold,
        until,
        opens: "Switch it on under Users".to_owned(),
    }
}

/// What closed an account crosses whole, with an end only where there is one. Without it the
/// refusal says nothing of an account and is read as any other.
#[test]
fn a_closed_account_crosses_with_all_that_is_known_of_it() {
    for until in [None, Some(Instant::from_seconds(1_800_000_000))] {
        let failure = Failure::Closed {
            service: "upstream".to_owned(),
            closed: closed(until),
        };
        let written = serde_json::to_string(&Refusal::from(&failure)).unwrap_or_default();
        assert_eq!(written.contains("until"), until.is_some(), "{written}");

        let read = serde_json::from_str::<Refusal>(&written).map(|read| read.failure("adapter"));

        assert!(
            matches!(
                &read,
                Ok(Failure::Closed { service, closed: said })
                    if service == "adapter" && *said == closed(until)
            ),
            "{read:?}"
        );
    }
    let bare = Refusal::new(Kind::Closed, "x").failure("adapter");
    assert!(matches!(bare, Failure::Refused { .. }));
}

/// What opens a closed account may be the upstream's own words, so it goes with them. What closed
/// the account stays, and stands beside no other refusal.
#[test]
fn what_opens_a_closed_account_goes_where_its_words_are_left_out() {
    let refusal = Refusal::from(&Failure::Closed {
        service: "upstream".to_owned(),
        closed: closed(None),
    });
    assert!(refusal.is_declared());
    let astray = Refusal {
        kind: Kind::Refused,
        ..refusal.clone()
    };
    assert!(!astray.is_declared());

    let without = refusal.without_its_words("sign_in");

    assert_eq!(
        without.closed.map(|closed| (closed.by, closed.opens)),
        Some((ClosedBy::NotTold, String::new()))
    );
}

/// Each way a port fails crosses as its own refusal and is read back as the same way.
#[test]
fn a_failure_crosses_and_is_read_back_as_itself() {
    let failures = [
        Failure::Unavailable {
            service: "upstream".to_owned(),
        },
        Failure::Unauthorised {
            service: "upstream".to_owned(),
        },
        Failure::Remembered {
            service: "upstream".to_owned(),
        },
        Failure::Refused {
            service: "upstream".to_owned(),
            detail: "odd".to_owned(),
        },
        Failure::Unsupported {
            service: "upstream".to_owned(),
            detail: "too new".to_owned(),
            behind: None,
        },
        Failure::Disallowed {
            service: "upstream".to_owned(),
            detail: "a closed path".to_owned(),
        },
        Failure::Closed {
            service: "upstream".to_owned(),
            closed: closed(None),
        },
    ];
    for failure in failures {
        let read = Refusal::from(&failure).failure("adapter");
        assert_eq!(
            std::mem::discriminant(&read),
            std::mem::discriminant(&failure)
        );
    }
}

/// A refusal from memory says so beside `unauthorised`, one the upstream gave just now leaves it
/// out, and one of another type that says it is none the contract declares.
#[test]
fn a_refusal_from_memory_crosses_as_unauthorised_and_says_it_is_one() {
    let service = "upstream".to_owned();
    let remembered = Refusal::from(&Failure::Remembered {
        service: service.clone(),
    });
    let just_now = Refusal::from(&Failure::Unauthorised { service });
    assert_eq!(
        serde_json::to_string(&remembered).unwrap_or_default(),
        r#"{"type":"unauthorised","detail":"upstream refused the credential earlier and was not asked again","remembered":true}"#
    );
    assert_eq!(
        serde_json::to_string(&just_now).unwrap_or_default(),
        r#"{"type":"unauthorised","detail":"upstream rejected the credential"}"#
    );

    let read = |written: &str| serde_json::from_str::<Refusal>(written).ok();
    let without = read(r#"{"type":"unauthorised","detail":"x"}"#);
    assert!(without
        .is_some_and(|refusal| matches!(refusal.failure("adapter"), Failure::Unauthorised { .. })));
    let astray = read(r#"{"type":"refused","detail":"x","remembered":true}"#);
    assert_eq!(astray.map(|refusal| refusal.is_declared()), Some(false));
}

/// A call nobody declared and a body that does not read are refused, and read as refused.
#[test]
fn what_only_a_contract_can_refuse_is_read_as_refused() {
    for kind in [Kind::UnknownOperation, Kind::NotAsked] {
        assert!(matches!(
            Refusal::new(kind, "x").failure("adapter"),
            Failure::Refused { .. }
        ));
    }
    assert_eq!(
        Refusal::unknown_operation("nope").kind,
        Kind::UnknownOperation
    );
}

/// An operation of a major the adapter speaks that it does not know is read as not offered
/// until it is updated, and one its upstream cannot perform as not offered.
#[test]
fn an_operation_an_adapter_does_not_know_is_read_as_not_offered() {
    let refusal = Refusal::not_known("astray");
    assert_eq!(refusal.kind, Kind::NotKnown);
    assert!(matches!(
        refusal.failure("adapter"),
        Failure::Unsupported { detail, behind: Some(_), .. } if detail.contains("astray")
    ));
    assert!(matches!(
        Refusal::new(Kind::Unsupported, "x").failure("adapter"),
        Failure::Unsupported { behind: None, .. }
    ));
}

#[test]
fn every_refusal_has_a_status_of_its_own_kind() {
    let statuses = [
        (Kind::Unavailable, 503),
        (Kind::Unauthorised, 502),
        (Kind::Closed, 502),
        (Kind::Refused, 500),
        (Kind::Unsupported, 500),
        (Kind::NotKnown, 500),
        (Kind::UnknownOperation, 404),
        (Kind::NotAsked, 400),
        (Kind::Disallowed, 400),
    ];
    for (kind, status) in statuses {
        assert_eq!(kind.status(), status);
    }
}

#[test]
fn a_body_that_is_not_the_request_is_refused_as_not_asked() {
    let read: Result<u32, Refusal> = asked(b"{\"x\":1}");
    assert_eq!(read.err().map(|refusal| refusal.kind), Some(Kind::NotAsked));
    assert_eq!(asked::<u32>(b"7").ok(), Some(7));
}

#[test]
fn an_answer_is_its_json_and_a_failure_is_its_refusal() {
    assert_eq!(answered(Ok(3_u8)).ok(), Some(Answer::Json(b"3".to_vec())));
    let failed: Result<u8, Failure> = Err(Failure::Unavailable {
        service: "upstream".to_owned(),
    });
    assert_eq!(
        answered(failed).err().map(|refusal| refusal.kind),
        Some(Kind::Unavailable)
    );
}

/// A refusal with a field the contract does not have is not one.
#[test]
fn a_refusal_reads_only_as_the_contract_writes_it() {
    let strict: Result<Refusal, _> =
        serde_json::from_str(r#"{"type":"refused","detail":"x","more":1}"#);
    assert!(strict.is_err());
    let written = serde_json::to_string(&Refusal::new(Kind::NotAsked, "x")).unwrap_or_default();
    assert_eq!(written, r#"{"type":"not-asked","detail":"x"}"#);
    let disallowed =
        serde_json::to_string(&Refusal::new(Kind::Disallowed, "x")).unwrap_or_default();
    assert_eq!(disallowed, r#"{"type":"disallowed","detail":"x"}"#);
}

/// What cannot be written down.
struct Unwritable;

impl serde::Serialize for Unwritable {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("no"))
    }
}

/// An answer that cannot be written is refused rather than sent half-written.
#[test]
fn an_answer_that_cannot_be_written_is_refused() {
    assert_eq!(
        answered(Ok(Unwritable)).err().map(|refusal| refusal.kind),
        Some(Kind::Refused)
    );
}

#[test]
fn applied_once_the_upstream_restarts_is_a_reset_and_at_once_is_said() {
    assert_eq!(answered(Ok(Applied::OnRestart)), Ok(Answer::Reset));
    assert_eq!(
        answered(Ok(Applied::Now)),
        Ok(Answer::Json(b"null".to_vec()))
    );
    assert_eq!(
        answered(Ok("on-restart".to_owned())),
        Ok(Answer::Json(b"\"on-restart\"".to_vec()))
    );
}
