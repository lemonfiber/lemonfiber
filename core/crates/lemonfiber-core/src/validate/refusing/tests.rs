use super::{refused, REFUSALS};
use crate::error::codes::cred::{GIVEN_REJECTED, GIVEN_UNANSWERED};
use crate::validate::{Credential, Validation};

fn indexer() -> Credential {
    Credential::Indexer {
        url: "http://indexer.test/api".to_owned(),
        key: "abc".to_owned(),
    }
}

fn usenet() -> Credential {
    Credential::Usenet {
        host: "news.test".to_owned(),
        port: 563,
        secure: true,
        user: "someone".to_owned(),
        pass: "secret".to_owned(),
    }
}

fn rejected() -> Validation {
    Validation::Rejected {
        detail: "the indexer refused the key".to_owned(),
    }
}

fn unreachable() -> Validation {
    Validation::Unreachable {
        detail: "connection refused".to_owned(),
    }
}

#[test]
fn a_refused_credential_and_an_unanswered_service_are_refused_apart_with_a_remedy_each() {
    for credential in [indexer(), usenet()] {
        let refusing = refused(&credential, &rejected());
        let unanswered = refused(&credential, &unreachable());

        assert_eq!(
            refusing.as_ref().map(|problem| problem.code),
            Some(GIVEN_REJECTED)
        );
        assert_eq!(
            unanswered.as_ref().map(|problem| problem.code),
            Some(GIVEN_UNANSWERED)
        );
        let remedies = [refusing, unanswered].map(|problem| {
            problem.and_then(|problem| problem.remedies.first().map(|remedy| remedy.action.clone()))
        });
        assert!(remedies.iter().all(Option::is_some), "{remedies:?}");
        assert_ne!(remedies[0], remedies[1]);
    }
}

#[test]
fn a_refusal_says_to_correct_a_refused_credential_and_to_wait_for_an_unanswered_service() {
    let said = |outcome: &Validation| {
        refused(&indexer(), outcome)
            .and_then(|problem| problem.remedies.first().map(|remedy| remedy.action.clone()))
            .unwrap_or_default()
    };

    assert!(said(&rejected()).starts_with("Correct the indexer's API key"));
    assert!(said(&unreachable()).contains("try again once it answers"));
}

#[test]
fn a_credential_the_service_accepted_is_not_refused() {
    let accepted = [
        Validation::Valid {
            observed: "answered a search".to_owned(),
        },
        Validation::Degraded {
            detail: "rate-limited".to_owned(),
        },
    ];
    for outcome in accepted {
        assert!(refused(&indexer(), &outcome).is_none(), "{outcome:?}");
    }
}

#[test]
fn a_refusal_carries_what_the_service_said() {
    let problem = refused(&usenet(), &unreachable());

    assert_eq!(
        problem.and_then(|problem| problem.detail),
        Some("connection refused".to_owned())
    );
}

#[test]
fn every_refusal_is_one_of_the_refusal_codes() {
    for outcome in [rejected(), unreachable()] {
        let code = refused(&indexer(), &outcome).map(|problem| problem.code);
        assert!(code.is_some_and(|code| REFUSALS.contains(&code)));
    }
}

#[test]
fn a_login_unproven_for_want_of_tls_is_told_to_reach_the_provider_over_tls() {
    let plaintext = Credential::Usenet {
        host: "news.test".to_owned(),
        port: 119,
        secure: false,
        user: "someone".to_owned(),
        pass: "secret".to_owned(),
    };

    let said = refused(&plaintext, &unreachable())
        .and_then(|problem| problem.remedies.first().map(|remedy| remedy.action.clone()));

    assert!(said.is_some_and(|said| said.contains("over TLS")));
}
