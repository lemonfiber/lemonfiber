use std::sync::{Arc, Mutex, PoisonError};

use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::http::{Method, Request, Response};
use lemonfiber_ports::service::{Opening, Untried};
use serde_json::{json, Map, Value};

use super::{limit_named, off_at_its_limit, Locking, Noted, Notes, TRIED_FILE};
use crate::client::Server;
use crate::testing::{server, Spoken, SIGNED_IN};

impl Locking for Spoken {
    const OWN_PROVIDER: &str = "own";
    const CLOSED_PROVIDER: Option<&str> = Some("closed");

    fn locked(policy: &Map<String, Value>) -> bool {
        off_at_its_limit(policy)
    }

    fn limit(policy: &Map<String, Value>) -> Option<i64> {
        limit_named(policy)
    }
}

/// A server that counts wrong passwords, locks at the limit, and holds one account, Bea's.
struct Counting {
    /// Her policy as it stands.
    policy: Map<String, Value>,
    /// Whether her account opens without a password.
    is_open: bool,
    /// Whether a sign-in that opens puts the count at none.
    resets: bool,
    /// What a sign-in answers in place of either.
    answers: Option<u16>,
    /// How many wrong passwords somebody else types right after the policy is first written.
    meanwhile: i64,
    /// How many policies are taken before the server stops answering.
    writes: usize,
    /// Every sign-out asked.
    left: usize,
    /// How often she was signed in as.
    tried: usize,
}

impl Counting {
    /// Bea's account with `count` of `limit` wrong passwords counted.
    fn at(count: i64, limit: i64) -> Self {
        let policy = json!({
            "IsDisabled": false,
            "InvalidLoginAttemptCount": count,
            "LoginAttemptsBeforeLockout": limit,
            "AuthenticationProviderId": "own",
            "EnabledFolders": ["films"],
        });
        Self {
            policy: policy.as_object().cloned().unwrap_or_default(),
            is_open: false,
            resets: true,
            answers: None,
            meanwhile: 0,
            writes: usize::MAX,
            left: 0,
            tried: 0,
        }
    }

    /// The wrong passwords counted.
    fn count(&self) -> i64 {
        self.policy
            .get("InvalidLoginAttemptCount")
            .and_then(Value::as_i64)
            .unwrap_or(i64::MIN)
    }

    /// Count `more` wrong passwords, locking at the limit.
    fn wrong(&mut self, more: i64) {
        let count = self.count() + more;
        self.policy
            .insert("InvalidLoginAttemptCount".to_owned(), count.into());
        let limit = self.policy.get("LoginAttemptsBeforeLockout");
        let limit = limit.and_then(Value::as_i64).unwrap_or(-1);
        if limit > 0 && count >= limit {
            self.policy.insert("IsDisabled".to_owned(), true.into());
        }
    }

    /// What it answers `request`.
    fn answered(&mut self, request: &Request) -> (u16, String) {
        let body = request.body.as_deref().unwrap_or_default();
        if request.url.ends_with("/Users/AuthenticateByName") {
            if !body.contains("Bea") {
                return (200, SIGNED_IN.to_owned());
            }
            self.tried += 1;
            return self.signed_in();
        }
        if request.url.ends_with("/Sessions/Logout") {
            self.left += 1;
            return (204, String::new());
        }
        if !request.url.contains("/Users/bea") {
            return (404, String::new());
        }
        if request.method == Method::Get {
            let account = json!({ "Name": "Bea", "Policy": self.policy });
            return (200, account.to_string());
        }
        if self.writes == 0 {
            return (503, String::new());
        }
        self.writes -= 1;
        self.policy = serde_json::from_str(body).unwrap_or_default();
        let more = std::mem::take(&mut self.meanwhile);
        self.wrong(more);
        (204, String::new())
    }

    /// What a sign-in as Bea without a password answers.
    fn signed_in(&mut self) -> (u16, String) {
        if let Some(status) = self.answers {
            return (status, String::new());
        }
        if self.is_open {
            if self.resets {
                self.policy
                    .insert("InvalidLoginAttemptCount".to_owned(), 0.into());
            }
            return (200, r#"{"AccessToken":"hers"}"#.to_owned());
        }
        self.wrong(1);
        (401, String::new())
    }
}

/// A client of `counting`, the server itself, and where its tries are noted.
fn house(name: &str, counting: Counting) -> (Server<Spoken>, Arc<Mutex<Counting>>, Notes, Scratch) {
    let held = Arc::new(Mutex::new(counting));
    let answering = Arc::clone(&held);
    let fake = Fake::handing(move |request| {
        let mut held = answering.lock().unwrap_or_else(PoisonError::into_inner);
        let (status, body) = held.answered(&request);
        Box::pin(async move {
            Ok(Response {
                status,
                headers: Vec::new(),
                body,
            })
        })
    });
    let kept = Scratch::named(name);
    assert!(std::fs::create_dir_all(&*kept).is_ok());
    let notes = Notes::beneath(&kept);
    (server(&fake), held, notes, kept)
}

/// What `held` says of Bea now: the count, and whether she is switched off.
fn now(held: &Mutex<Counting>) -> (i64, bool) {
    let held = held.lock().unwrap_or_else(PoisonError::into_inner);
    let is_off = held.policy.get("IsDisabled") == Some(&Value::Bool(true));
    (held.count(), is_off)
}

/// However many wrong passwords stand against an account, a try leaves as many and locks
/// nobody, whether it opens or not.
#[tokio::test]
async fn a_try_leaves_the_count_as_it_was_and_locks_nobody() {
    for (count, limit) in [(0, 5), (1, 5), (4, 5), (1, 2), (0, -1), (7, -1)] {
        for (is_open, resets) in [(false, true), (true, true), (true, false)] {
            let counting = Counting {
                is_open,
                resets,
                ..Counting::at(count, limit)
            };
            let (client, held, notes, kept) = house("opening-count", counting);

            let told = client.opens_without_password("bea", &notes).await;

            let expected = if is_open {
                Opening::Opens
            } else {
                Opening::Asks
            };
            let case = format!("{count} of {limit}, {is_open}, {resets}");
            assert_eq!(told.ok(), Some(expected), "{case}");
            assert_eq!(now(&held), (count, false), "{case}");
            assert!(!kept.join(TRIED_FILE).exists(), "{case}");
            let held = held.lock().unwrap_or_else(PoisonError::into_inner);
            assert_eq!(held.left, usize::from(is_open), "{case}");
            assert_eq!(held.policy.get("EnabledFolders"), Some(&json!(["films"])));
        }
    }
}

/// A wrong password somebody else types meanwhile stays counted.
#[tokio::test]
async fn what_somebody_else_types_meanwhile_stays_counted() {
    let counting = Counting {
        meanwhile: 1,
        ..Counting::at(2, 5)
    };
    let (client, held, notes, _kept) = house("opening-meanwhile", counting);

    let told = client.opens_without_password("bea", &notes).await;

    assert_eq!(told.ok(), Some(Opening::Asks));
    assert_eq!(now(&held), (3, false));
}

/// An account that is off, locked, closed, answered elsewhere, or whose count or limit does
/// not serve is never signed in to, and is said as what it is.
#[tokio::test]
async fn an_account_not_to_be_tried_is_said_as_what_it_is() {
    let with = |count: i64, limit: i64, name: &str, value: Value| {
        let mut counting = Counting::at(count, limit);
        counting.policy.insert(name.to_owned(), value);
        counting
    };
    let provider = "AuthenticationProviderId";
    for (counting, because) in [
        (with(0, 5, "IsDisabled", json!(true)), Some(Untried::Off)),
        (with(5, 5, "IsDisabled", json!(true)), Some(Untried::Locked)),
        (with(0, 5, provider, json!("closed")), Some(Untried::Closed)),
        (
            with(0, 5, provider, json!("ldap")),
            Some(Untried::Outside {
                by: "ldap".to_owned(),
            }),
        ),
        (Counting::at(0, 1), None),
        (Counting::at(0, 0), None),
        (Counting::at(-1, 5), None),
        (with(0, 5, "InvalidLoginAttemptCount", Value::Null), None),
    ] {
        let was = counting.policy.clone();
        let (client, held, notes, _kept) = house("opening-shut", counting);

        let told = client.opens_without_password("bea", &notes).await;

        let said = match told {
            Ok(Opening::Untried { because }) => because,
            told => unreachable!("{was:?} was tried: {told:?}"),
        };
        match because {
            Some(because) => assert_eq!(said, because),
            None => assert!(matches!(said, Untried::Unclear { .. }), "{said:?}"),
        }
        let held = held.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!((held.tried, &held.policy), (0, &was));
    }

    let (client, held, notes, _kept) = house("opening-gone", Counting::at(0, 5));
    let told = client.opens_without_password("nobody", &notes).await;
    assert!(matches!(told, Ok(Opening::Untried { .. })), "{told:?}");
    assert_eq!(now(&held), (0, false));
}

/// A sign-in that answers neither tells nothing, and leaves the count as it was.
#[tokio::test]
async fn a_sign_in_that_answers_neither_tells_nothing() {
    for (answers, count) in [(403, 2), (200, 0)] {
        let counting = Counting {
            answers: Some(answers),
            ..Counting::at(count, 5)
        };
        let (client, held, notes, _kept) = house("opening-neither", counting);

        let told = client.opens_without_password("bea", &notes).await;

        assert!(
            matches!(
                told,
                Ok(Opening::Untried {
                    because: Untried::Unclear { .. }
                })
            ),
            "{told:?}"
        );
        assert_eq!(now(&held), (count, false));
    }
}

/// An account somebody switched off or locked while it was tried from no count is left so.
#[tokio::test]
async fn an_account_shut_meanwhile_is_left_as_it_is() {
    let (client, held, notes, _kept) = house("opening-shut-meanwhile", Counting::at(0, 5));
    let stood = Noted {
        id: "bea".to_owned(),
        count: 0,
    };
    held.lock().unwrap_or_else(PoisonError::into_inner).wrong(5);

    let back = client.counted_back(&stood, &super::Answered::Refused).await;

    assert!(back.is_ok());
    assert_eq!(now(&held), (5, true));

    assert_eq!(notes.write(&stood), Ok(()));
    assert_eq!(client.settled(&notes).await, Ok(()));
    assert_eq!(now(&held), (5, true));
    assert_eq!(notes.read(), Ok(None));
}

/// A try that was cut off is settled before the next one and at the start; while it cannot be,
/// nobody is tried.
#[tokio::test]
async fn a_try_that_was_cut_off_is_settled_before_anything_else() {
    let counting = Counting {
        writes: 1,
        is_open: true,
        ..Counting::at(3, 5)
    };
    let (client, held, notes, _kept) = house("opening-cut-off", counting);

    assert!(client.opens_without_password("bea", &notes).await.is_err());
    assert_eq!(now(&held), (0, false));

    let told = client.opens_without_password("bea", &notes).await;
    assert!(
        matches!(&told, Ok(Opening::Untried { because: Untried::Unclear { why } })
            if why.contains("still has to get its count")),
        "{told:?}"
    );
    let writes = |more: usize| {
        let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
        held.writes = more;
        held.tried
    };
    assert_eq!(writes(usize::MAX), 1);

    client
        .settling(&notes, std::time::Duration::from_millis(1))
        .await;

    assert_eq!(now(&held), (3, false));
    assert_eq!(client.settled(&notes).await, Ok(()));
}

/// A note that cannot be written, read or kept keeps an account from being tried, and one of
/// another account is not let go.
#[tokio::test]
async fn nobody_is_tried_without_a_note() {
    let (client, held, _, kept) = house("opening-unnoted", Counting::at(0, 5));
    let nowhere = Notes::beneath(&kept.join("gone"));
    let told = client.opens_without_password("bea", &nowhere).await;
    assert!(
        matches!(&told, Ok(Opening::Untried { because: Untried::Unclear { why } })
            if why.contains("could not be noted")),
        "{told:?}"
    );

    let notes = Notes::beneath(&kept);
    let stood = Noted {
        id: "ada".to_owned(),
        count: 2,
    };
    assert_eq!(notes.write(&stood), Ok(()));
    assert_eq!(notes.forget("bea"), Ok(()));
    assert_eq!(notes.read(), Ok(Some(stood)));
    assert_eq!(client.settled(&notes).await, Ok(()));
    assert_eq!(notes.read(), Ok(None));

    assert!(std::fs::write(kept.join(TRIED_FILE), "{").is_ok());
    assert!(client.settled(&notes).await.is_err());
    assert!(std::fs::remove_file(kept.join(TRIED_FILE)).is_ok());
    assert!(std::fs::create_dir(kept.join(TRIED_FILE)).is_ok());
    assert!(notes.read().is_err());
    assert_eq!(held.lock().unwrap_or_else(PoisonError::into_inner).tried, 0);
}
