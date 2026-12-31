//! Asking an adapter, and holding what it answers to the contract.
//!
//! Every call is a `POST` of what is asked to the operation's path, under the plugin's own
//! key. What comes back is read only if it is one of the answers the contract declares: a
//! success whose body decodes as the operation's answer, or a refusal whose body decodes
//! as one. Anything else, a status nobody declared, a body past the operation's bound
//! ([`LARGEST`] unless it declares more), a field the type does not have, is refused, never
//! read, and told to the [`Witness`], so the plugin's standing records that it answered
//! outside its contract. A call no whole answer came to is no answer, and nothing is told
//! of it: an adapter that refused the connection or could not be reached is absent, and one
//! that took the call and was cut off, or did not answer within its deadline ([`DEADLINE`]
//! unless it declares longer), failed that call alone.
//!
//! The deadline travels on the request and the transport applies it, so a call that was
//! taken and never answered in full is told apart from one that never connected.

use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_ports::http::{Fetched, Http, Method, Request, Unreachable};
use lemonfiber_ports::service::Failure;

use crate::ahead::{ahead, Ahead};
use crate::wire::{self, Refusal};
use crate::worded::{issued, secrets, words, Withholding};

/// What an answer of [`wire::RESET`] reads as: applied, in force once the upstream
/// restarts, which an operation answering anything but
/// [`Applied`](lemonfiber_ports::service::Applied) or
/// [`Claim`](lemonfiber_ports::service::Claim) does not read.
const ON_RESTART: &str = "\"on-restart\"";

/// What an adapter's own account of itself is named in what is witnessed about it.
const ABOUT: &str = "about";

/// What an adapter's word on its upstream is named in what is witnessed about it.
const READY: &str = "ready";

/// The most an answer may carry, in bytes, where its operation declares no more.
pub const LARGEST: usize = 1024 * 1024;

/// What a call made without the key carries: nothing an operation could read.
const UNKEYED_ASKED: &str = "{}";

/// How long an answer may take, where its operation declares no longer.
pub const DEADLINE: Duration = Duration::from_secs(15);

/// What one operation's answer is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// The most it may carry, in bytes.
    pub largest: usize,
    /// How long it may take.
    pub deadline: Duration,
}

impl Bounds {
    /// [`LARGEST`] and [`DEADLINE`].
    pub const STANDARD: Self = Self {
        largest: LARGEST,
        deadline: DEADLINE,
    };
}

/// One operation as it is asked of an adapter.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Call<'c> {
    /// The capability, as the vocabulary names it.
    pub(crate) capability: &'c str,
    /// The major of its contract.
    pub(crate) major: u32,
    /// The operation.
    pub(crate) operation: &'c str,
    /// The minor of its major it was added at.
    pub(crate) since: u32,
    /// What its answer is held to.
    pub(crate) bounds: Bounds,
    /// What describes the request it takes, each field dated.
    pub(crate) described: &'c serde_json::Value,
    /// Each place its answer holds a secret, as [`crate::Operation::secret`].
    pub(crate) secret: &'c [&'c str],
}

/// Who is told when an adapter answers outside its contract, or that its upstream refused
/// the credential it asks with.
pub trait Witness: Send + Sync {
    /// The adapter answered `operation` outside its contract, for `why`.
    fn nonconforming(&self, operation: &str, why: &str);

    /// The adapter refused `operation` since its upstream refused the credential it asks
    /// with.
    fn credential_refused(&self, _operation: &str) {}
}

/// Told nothing: for a client nothing keeps standing for.
struct Unwitnessed;

impl Witness for Unwitnessed {
    fn nonconforming(&self, _operation: &str, _why: &str) {}
}

/// An adapter the core asks, as the service the manifest names it.
#[derive(Clone)]
pub struct Contracted {
    http: Arc<dyn Http>,
    base: String,
    key: String,
    service: String,
    speaks: Vec<String>,
    plugin: Option<String>,
    witness: Arc<dyn Witness>,
    withholding: Arc<dyn Withholding>,
}

impl std::fmt::Debug for Contracted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Contracted")
            .field("base", &self.base)
            .field("service", &self.service)
            .finish_non_exhaustive()
    }
}

impl Contracted {
    /// The adapter at `base`, named `service`, asked under `key`. Whatever may be a secret in what it
    /// is asked is told to `withholding`, and so is every word it answers before it is read: each
    /// text a service may have written, and the words of a refusal that are not its own.
    #[must_use]
    pub fn new(
        http: Arc<dyn Http>,
        base: impl Into<String>,
        service: impl Into<String>,
        key: impl Into<String>,
        withholding: Arc<dyn Withholding>,
    ) -> Self {
        Self {
            http,
            base: base.into(),
            key: key.into(),
            service: service.into(),
            speaks: Vec::new(),
            plugin: None,
            witness: Arc::new(Unwitnessed),
            withholding,
        }
    }

    /// The same adapter, its manifest declaring the contracts `speaks` names, each at the
    /// minor written there. One said to declare none is asked as one at minor `0`.
    #[must_use]
    pub fn declaring(mut self, speaks: &[String]) -> Self {
        speaks.clone_into(&mut self.speaks);
        self
    }

    /// The same adapter, with what it answers outside its contract told to `witness`.
    #[must_use]
    pub fn witnessed_by(mut self, witness: Arc<dyn Witness>) -> Self {
        self.witness = witness;
        self
    }

    /// The service the manifest names this adapter.
    #[must_use]
    pub fn service(&self) -> &str {
        &self.service
    }

    /// The same adapter, brought by `plugin`, which is named where only an update of it may do
    /// what is asked; the service is named where nothing is said to have brought it.
    #[must_use]
    pub fn brought_by(mut self, plugin: Option<&str>) -> Self {
        self.plugin = plugin.map(str::to_owned);
        self
    }

    /// Ask what `call` names with `asked`, and read the answer as `R`.
    ///
    /// Nothing is sent where `asked` holds a field added after the minor the adapter declares,
    /// or leaves out one that may be left out only after it.
    ///
    /// # Errors
    ///
    /// [`Failure::Unsupported`] naming the plugin to update where `asked` holds such a field,
    /// or where the adapter answers that it does not know the operation;
    /// [`Failure::Refused`] where `asked` leaves out what the adapter has to be told;
    /// [`Failure::Unavailable`] where the adapter refused the connection or cannot be reached;
    /// the failure a declared refusal names; [`Failure::Unauthorised`] where the adapter
    /// refused the key; [`Failure::Refused`] for an answer outside the contract, and where the
    /// adapter took the call and gave no whole answer.
    pub(crate) async fn call<A, R>(&self, call: &Call<'_>, asked: &A) -> Result<R, Failure>
    where
        A: serde::Serialize + Sync,
        R: serde::de::DeserializeOwned,
    {
        let both = serde_json::to_value(asked)
            .and_then(|held| serde_json::to_string(asked).map(|written| (held, written)));
        let carries_a_secret = crate::carrying::carries_a_secret(call.capability, call.operation);
        if let (true, Ok((asked, _))) = (carries_a_secret, &both) {
            self.withholding
                .handed(secrets(call.capability, call.operation, asked));
        }
        let written = self.reaches(call, both)?;
        let path = crate::path(call.capability, call.major, call.operation);
        let fetched = self
            .exchange(Method::Post, &path, Some(written), call.bounds, true)
            .await?;
        let answer = self
            .answer(call.operation, &fetched, carries_a_secret)
            .map_err(|failure| self.named(call, failure))?;
        let answer = self.worded(call, answer);
        serde_json::from_str(&answer).map_err(|why| {
            let unread = if carries_a_secret {
                format!("at line {} column {}", why.line(), why.column())
            } else {
                why.to_string()
            };
            self.outside(
                call.operation,
                &format!("the answer did not read: {unread}"),
            )
        })
    }

    /// `answer`, which the adapter gave to `call`, with what its words may not repeat taken out, the
    /// secrets it holds itself among that.
    fn worded<'a>(&self, call: &Call<'_>, answer: &'a str) -> Cow<'a, str> {
        let Ok(mut read) = serde_json::from_str::<serde_json::Value>(answer) else {
            return Cow::Borrowed(answer);
        };
        let issued = issued(call.secret, &read);
        if !issued.is_empty() {
            self.withholding.handed(issued);
        }
        let words = words(call.capability, call.operation, &mut read);
        if !words.is_empty() && self.withholding.withhold(words) {
            Cow::Owned(read.to_string())
        } else {
            Cow::Borrowed(answer)
        }
    }

    /// The minor the adapter declares of the contract `call` is of.
    fn minor(&self, call: &Call<'_>) -> u32 {
        crate::declared_minor(&self.speaks, call.capability, call.major).unwrap_or(0)
    }

    /// What it is to be asked as it is written, where the adapter's declared minor of the
    /// contract reaches every field of it, as `call` describes them.
    fn reaches(
        &self,
        call: &Call<'_>,
        asked: serde_json::Result<(serde_json::Value, String)>,
    ) -> Result<String, Failure> {
        let (asked, written) = asked.map_err(|why| self.refused(&why.to_string()))?;
        let minor = self.minor(call);
        match ahead(&asked, call.described, minor) {
            None => Ok(written),
            Some(Ahead::Added(field)) => Err(self.behind(
                call,
                &format!("{} came at minor {}", field.named, field.since),
            )),
            Some(Ahead::Missing(field)) => Err(self.refused(&format!(
                "it declares {}@{} at minor {minor}, and {} may be left out only from minor {}, \
                 so it was not asked",
                call.capability, call.major, field.named, field.since
            ))),
        }
    }

    /// `failure`, which the adapter answered `call` with, naming the plugin to update where the
    /// adapter does not know the operation.
    fn named(&self, call: &Call<'_>, failure: Failure) -> Failure {
        match failure {
            Failure::Unsupported {
                detail,
                behind: Some(_),
                ..
            } => self.behind(
                call,
                &format!(
                    "{} came at minor {}, and it answered: {detail}",
                    call.operation, call.since
                ),
            ),
            failure => failure,
        }
    }

    /// The failure of what an update of the plugin may bring, `newer` saying what is newer than
    /// the contract it declares.
    fn behind(&self, call: &Call<'_>, newer: &str) -> Failure {
        Failure::Unsupported {
            service: self.service.clone(),
            detail: format!(
                "it declares {}@{} at minor {}, and {newer}",
                call.capability,
                call.major,
                self.minor(call)
            ),
            behind: Some(self.plugin.clone().unwrap_or_else(|| self.service.clone())),
        }
    }

    /// What the adapter says it is: the contracts it speaks and the upstream releases it
    /// supports.
    ///
    /// # Errors
    ///
    /// [`Failure::Unavailable`] where the adapter refused the connection or cannot be
    /// reached; the failure a declared refusal names; [`Failure::Unauthorised`] where the
    /// adapter refused the key; [`Failure::Refused`] for an answer outside the contract, and
    /// where the adapter took the call and gave no whole answer.
    pub async fn about(&self) -> Result<crate::adapter::About, Failure> {
        self.own(&crate::adapter::about_path(), ABOUT).await
    }

    /// Whether the adapter says its upstream answers.
    ///
    /// # Errors
    ///
    /// As [`Self::about`].
    pub async fn ready(&self) -> Result<bool, Failure> {
        self.own(&crate::adapter::ready_path(), READY).await
    }

    /// The status the adapter answers `operation` with when it is asked without the key.
    ///
    /// # Errors
    ///
    /// [`Failure::Unavailable`] where the adapter refused the connection or cannot be
    /// reached; [`Failure::Refused`] where it took the call and did not answer in time.
    pub async fn unkeyed(&self, operation: &crate::Operation) -> Result<u16, Failure> {
        let asked = Some(UNKEYED_ASKED.to_owned());
        self.exchange(
            Method::Post,
            &operation.path(),
            asked,
            Bounds::STANDARD,
            false,
        )
        .await
        .map(|fetched| fetched.status)
    }

    /// What the adapter answers a keyed `GET` of `path`, its own `name`d route, read as `R`.
    async fn own<R: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        name: &str,
    ) -> Result<R, Failure> {
        let fetched = self
            .exchange(Method::Get, path, None, Bounds::STANDARD, true)
            .await?;
        let answer = self.answer(name, &fetched, false)?;
        serde_json::from_str(answer)
            .map_err(|why| self.outside(name, &format!("the answer did not read: {why}")))
    }

    /// Send what was asked, written, and wait for the adapter's response.
    ///
    /// Everything a call decides before decoding is decided here and in [`Self::answer`],
    /// outside the generic [`Self::call`], so it is compiled and tested once rather than
    /// once per operation.
    async fn exchange(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
        bounds: Bounds,
        keyed: bool,
    ) -> Result<Fetched, Failure> {
        let key = keyed.then(|| ("Authorization".to_owned(), format!("Bearer {}", self.key)));
        let request = Request {
            method,
            url: format!("{}{path}", self.base.trim_end_matches('/')),
            headers: key
                .into_iter()
                .chain([
                    ("Content-Type".to_owned(), wire::JSON.to_owned()),
                    ("Accept".to_owned(), wire::JSON.to_owned()),
                ])
                .collect(),
            body,
            pinned: None,
            deadline: Some(bounds.deadline),
        };
        self.http
            .fetch(&request, bounds.largest)
            .await
            .map_err(|unreached| self.unanswered(bounds.deadline, &unreached))
    }

    /// What a call that drew no whole answer reads as: failed where the adapter took it,
    /// absent where it never connected. Neither is an answer, so neither is witnessed.
    fn unanswered(&self, deadline: Duration, unreached: &Unreachable) -> Failure {
        if unreached.connected {
            return self.refused(&format!(
                "it took the call and gave no whole answer within {deadline:?}: {}",
                unreached.reason
            ));
        }
        Failure::Unavailable {
            service: self.service.clone(),
        }
    }

    /// The JSON one response answers with, if it is an answer the contract declares. Where the
    /// operation `carries_a_secret`, a refusal that does not say its words are the adapter's own
    /// is read without them.
    fn answer<'r>(
        &self,
        operation: &str,
        fetched: &'r Fetched,
        carries_a_secret: bool,
    ) -> Result<&'r str, Failure> {
        let Some(bytes) = fetched.bytes.as_deref() else {
            return Err(self.outside(operation, "the answer is larger than the contract allows"));
        };
        let Ok(body) = std::str::from_utf8(bytes) else {
            return Err(self.outside(operation, "the answer is not text"));
        };
        match fetched.status {
            200 => Ok(body),
            204 if body.is_empty() => Ok("null"),
            wire::RESET if body.is_empty() => Ok(ON_RESTART),
            401 => Err(Failure::Unauthorised {
                service: self.service.clone(),
            }),
            status if is_problem(fetched) => match serde_json::from_str::<Refusal>(body) {
                Ok(refusal) if refusal.kind.status() == status && refusal.is_declared() => {
                    if refusal.kind == wire::Kind::Unauthorised {
                        self.witness.credential_refused(operation);
                    }
                    let refusal = self.said(operation, refusal, carries_a_secret);
                    Err(refusal.failure(&self.service))
                }
                _ => Err(self.outside(operation, &format!("a refusal at {status} did not read"))),
            },
            status => Err(self.outside(
                operation,
                &format!("{status} is not an answer the contract declares"),
            )),
        }
    }

    /// `refusal` of `operation` as it may be passed on: as it is where every word of it is the
    /// adapter's own, without its words where the operation `carries_a_secret`, and with what they
    /// may not repeat taken out otherwise.
    fn said(&self, operation: &str, mut refusal: Refusal, carries_a_secret: bool) -> Refusal {
        if refusal.own_words {
            return refusal;
        }
        if carries_a_secret {
            return refusal.without_its_words(operation);
        }
        self.withholding.withhold(vec![&mut refusal.detail]);
        refusal
    }

    /// An answer outside the contract: told to the witness, and refused.
    fn outside(&self, operation: &str, why: &str) -> Failure {
        self.witness.nonconforming(operation, why);
        self.refused(why)
    }

    /// A refusal blamed on this adapter.
    fn refused(&self, why: &str) -> Failure {
        Failure::Refused {
            service: self.service.clone(),
            detail: why.to_owned(),
        }
    }
}

/// Whether a response declares itself a problem document.
fn is_problem(fetched: &Fetched) -> bool {
    fetched
        .header("content-type")
        .is_some_and(|kind| kind.starts_with(wire::PROBLEM))
}

#[cfg(test)]
mod tests;
