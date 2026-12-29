//! Whether an account opens without a password, told by signing in to it once without one.
//!
//! The try counts against the account where it is refused, so it is made to leave no trace in
//! that count: a count above none is lowered by one first, which the refusal makes right again
//! by itself, and any other is put back afterwards. What has to be put back is noted beneath
//! the adapter's configuration directory before anything is changed ([`Notes`]).

use lemonfiber_ports::http::{Method, Response};
use lemonfiber_ports::service::{Failure, Opening, Untried};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::client::{Dialect, Server, SIGN_IN};

mod notes;

pub use notes::{Noted, Notes, TRIED_FILE};

/// The device every try signs in as, so a server that lists devices lists one.
pub const TRYING_DEVICE: &str = "lemonfiber-try";

/// Where a session ends itself.
const SIGN_OUT: &str = "/Sessions/Logout";

/// The wrong passwords counted against an account, in its policy.
const WRONG_SO_FAR: &str = "InvalidLoginAttemptCount";

/// How many of them lock it, in its policy.
const WRONG_BEFORE_LOCKOUT: &str = "LoginAttemptsBeforeLockout";

/// The limit that is none.
pub const NO_LIMIT: i64 = -1;

/// Whether the account is switched off, in its policy.
const DISABLED: &str = "IsDisabled";

/// What answers the account's sign-in, in its policy.
const PROVIDER: &str = "AuthenticationProviderId";

/// The answer of a server that holds no such account.
const ABSENT: u16 = 404;

/// The answer of a server that does not take the password.
const NOT_TAKEN: u16 = 401;

/// How one server of the family says that an account is not to be tried.
pub trait Locking: Dialect {
    /// The provider that checks a password against the server's own accounts.
    const OWN_PROVIDER: &str;

    /// The provider that refuses every password, where the server has one.
    const CLOSED_PROVIDER: Option<&str>;

    /// Whether `policy` says that the account is locked after wrong passwords.
    fn locked(policy: &Map<String, Value>) -> bool;

    /// How many wrong passwords lock the account `policy` is of, [`NO_LIMIT`] where none do:
    /// nothing where the server does not say so in a number it is known to use.
    fn limit(policy: &Map<String, Value>) -> Option<i64>;
}

/// The limit `policy` names, for a server that keeps one with each account.
#[must_use]
pub fn limit_named(policy: &Map<String, Value>) -> Option<i64> {
    let limit = policy.get(WRONG_BEFORE_LOCKOUT).and_then(Value::as_i64);
    limit.filter(|limit| *limit == NO_LIMIT || *limit > 0)
}

/// Whether `policy` says that the account is switched off with as many wrong passwords counted
/// as lock it, which is how a server says that it locked it which has no other word for it.
#[must_use]
pub fn off_at_its_limit(policy: &Map<String, Value>) -> bool {
    let count = policy.get(WRONG_SO_FAR).and_then(Value::as_i64);
    let limit = limit_named(policy).filter(|limit| *limit != NO_LIMIT);
    let is_at_limit = count
        .zip(limit)
        .is_some_and(|(count, limit)| count >= limit);
    is_off(policy) && is_at_limit
}

/// Whether `policy` says that the account is switched off.
fn is_off(policy: &Map<String, Value>) -> bool {
    policy.get(DISABLED) == Some(&Value::Bool(true))
}

/// One account, as far as a try goes.
#[derive(Deserialize)]
struct Account {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Policy")]
    policy: Map<String, Value>,
}

impl Account {
    /// The wrong passwords counted against it, where that reads as a number of them.
    fn count(&self) -> Option<i64> {
        let wrong = self.policy.get(WRONG_SO_FAR).and_then(Value::as_i64);
        wrong.filter(|wrong| *wrong >= 0)
    }
}

/// What signing in without a password came to.
enum Answered {
    /// A session, by its token.
    Opened(String),
    /// The password was not taken.
    Refused,
    /// Neither.
    Unclear(String),
}

/// An account left untried for `why`.
fn unclear(why: impl Into<String>) -> Opening {
    Opening::Untried {
        because: Untried::Unclear { why: why.into() },
    }
}

/// Why an account with `policy` is not to be tried, with the wrong passwords counted against
/// it where it is.
fn countable<D: Locking>(account: &Account) -> Result<i64, Untried> {
    let policy = &account.policy;
    if D::locked(policy) {
        return Err(Untried::Locked);
    }
    if is_off(policy) {
        return Err(Untried::Off);
    }
    let provider = policy.get(PROVIDER).and_then(Value::as_str);
    match provider.filter(|by| !by.is_empty() && !by.eq_ignore_ascii_case(D::OWN_PROVIDER)) {
        Some(by) if D::CLOSED_PROVIDER.is_some_and(|shut| by.eq_ignore_ascii_case(shut)) => {
            return Err(Untried::Closed)
        }
        Some(by) => return Err(Untried::Outside { by: by.to_owned() }),
        None => {}
    }
    let why = match (account.count(), D::limit(policy)) {
        (Some(_), Some(1)) => "one wrong password locks it",
        (Some(wrong), Some(_)) => return Ok(wrong),
        _ => "its count of wrong passwords or the limit to it does not read",
    };
    Err(Untried::Unclear {
        why: why.to_owned(),
    })
}

impl<D: Locking> Server<D> {
    /// Whether the account `id` opens without a password, told by signing in to it once, with
    /// `notes` keeping what has to be put back.
    ///
    /// # Errors
    ///
    /// Where the administrator is refused or nothing answers.
    pub async fn opens_without_password(
        &self,
        id: &str,
        notes: &Notes,
    ) -> Result<Opening, Failure> {
        let _alone = notes.alone().await;
        if let Err(why) = self.settled_alone(notes).await {
            return Ok(unclear(format!(
                "an account tried before still has to get its count of wrong passwords back: {why}"
            )));
        }
        let Some(account) = self.account(id).await? else {
            return Ok(unclear("it is not there"));
        };
        let wrong = match countable::<D>(&account) {
            Ok(wrong) => wrong,
            Err(because) => return Ok(Opening::Untried { because }),
        };
        let stood = Noted {
            id: id.to_owned(),
            count: wrong,
        };
        if let Err(why) = notes.write(&stood) {
            return Ok(unclear(format!(
                "its count of wrong passwords could not be noted: {why}"
            )));
        }
        if wrong > 0 {
            self.recounted(id, |now| Some(now - 1)).await?;
        }
        let answered = self.tried(&account.name).await?;
        self.counted_back(&stood, &answered).await?;
        let _ = notes.forget(id);
        Ok(match answered {
            Answered::Opened(_) => Opening::Opens,
            Answered::Refused => Opening::Asks,
            Answered::Unclear(why) => unclear(why),
        })
    }

    /// Put back the count a try that was cut off left changed, as `notes` says: not on an
    /// account that is gone or was locked since, whose count says why.
    ///
    /// # Errors
    ///
    /// Why it could not be, with the note kept.
    pub async fn settled(&self, notes: &Notes) -> Result<(), String> {
        let _alone = notes.alone().await;
        self.settled_alone(notes).await
    }

    /// [`Self::settled`], asked again every `every` until it is.
    pub async fn settling(&self, notes: &Notes, every: std::time::Duration) {
        while self.settled(notes).await.is_err() {
            tokio::time::sleep(every).await;
        }
    }

    /// [`Self::settled`], while nothing else is tried.
    async fn settled_alone(&self, notes: &Notes) -> Result<(), String> {
        let Some(stood) = notes.read()? else {
            return Ok(());
        };
        let account = self.account(&stood.id).await;
        let account = account.map_err(|why| why.to_string())?;
        if account.is_some_and(|one| !D::locked(&one.policy)) {
            self.recounted(&stood.id, |_| Some(stood.count))
                .await
                .map_err(|why| why.to_string())?;
        }
        notes.forget(&stood.id)
    }

    /// Make the count of the account `noted` names what it was before the try `answered`.
    async fn counted_back(&self, stood: &Noted, answered: &Answered) -> Result<(), Failure> {
        let was = stood.count;
        let right = |now: i64| match answered {
            Answered::Refused if was > 0 => None,
            Answered::Refused => Some(now - 1),
            Answered::Opened(_) => Some(was).filter(|was| now < *was),
            Answered::Unclear(_) => Some(was).filter(|was| now != *was),
        };
        let account = self.account(&stood.id).await?;
        let is_shut = account.is_some_and(|one| D::locked(&one.policy) || is_off(&one.policy));
        if is_shut && was == 0 {
            return Ok(());
        }
        self.recounted(&stood.id, right).await
    }

    /// The account `id`, or nothing where the server holds none.
    async fn account(&self, id: &str) -> Result<Option<Account>, Failure> {
        let response = self
            .as_admin(Method::Get, &format!("/Users/{id}"), None)
            .await?;
        if response.status == ABSENT {
            return Ok(None);
        }
        self.endpoint()
            .decode(&response, "the account could not be read")
            .map(Some)
    }

    /// Change the count of the account `id` to what `right` makes of it, read again just
    /// before, and nothing else of its policy. Nothing is written where `right` says nothing,
    /// the count is that already, or the account is gone.
    async fn recounted(
        &self,
        id: &str,
        right: impl Fn(i64) -> Option<i64> + Send,
    ) -> Result<(), Failure> {
        let Some(mut account) = self.account(id).await? else {
            return Ok(());
        };
        let now = account.count().unwrap_or_default();
        let Some(wrong) = right(now).filter(|wrong| *wrong >= 0 && *wrong != now) else {
            return Ok(());
        };
        account.policy.insert(WRONG_SO_FAR.to_owned(), wrong.into());
        let body = Value::Object(account.policy).to_string();
        let path = format!("/Users/{id}/Policy");
        let response = self.as_admin(Method::Post, &path, Some(body)).await?;
        self.endpoint().expect_success(&response)
    }

    /// Sign in once as `name` without a password, ending the session that opens at once.
    async fn tried(&self, name: &str) -> Result<Answered, Failure> {
        let body = serde_json::json!({ "Username": name, "Pw": "" }).to_string();
        let mut request = self.request(Method::Post, SIGN_IN, Some(body));
        request.headers.push((
            D::SIGNING_IN_HEADER.to_owned(),
            D::signing_in(TRYING_DEVICE),
        ));
        let response = self.endpoint().send(&request).await?;
        let answered = answered(&response);
        if let Answered::Opened(token) = &answered {
            let leaving = Self::carried(&self.request(Method::Post, SIGN_OUT, None), token);
            let left = self.endpoint().send(&leaving).await?;
            self.endpoint().expect_success(&left)?;
        }
        Ok(answered)
    }
}

/// What `response` says of a sign-in without a password.
fn answered(response: &Response) -> Answered {
    #[derive(Deserialize)]
    struct Session {
        #[serde(rename = "AccessToken", default)]
        token: String,
    }
    if response.status == NOT_TAKEN {
        return Answered::Refused;
    }
    if !response.is_success() {
        return Answered::Unclear(format!("its sign-in answered {}", response.status));
    }
    match serde_json::from_str::<Session>(&response.body) {
        Ok(session) if !session.token.is_empty() => Answered::Opened(session.token),
        _ => Answered::Unclear("its sign-in opened no session that reads".to_owned()),
    }
}

#[cfg(test)]
mod tests;
