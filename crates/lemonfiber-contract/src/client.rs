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

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_ports::http::{Fetched, Http, Method, Request, Unreachable};
use lemonfiber_ports::service::Failure;

use crate::wire::{self, Refusal};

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

/// Who is told when an adapter answers outside its contract, or that its upstream refused
/// the credential it asks with.
pub trait Witness: Send + Sync {
    /// The adapter answered `operation` outside its contract, for `why`.
    fn nonconforming(&self, operation: &str, why: &str);

    /// The adapter refused `operation` since its upstream refused the credential it asks
    /// with.
    fn credential_refused(&self, _operation: &str) {}
}

/// One call of a contract, as a [`Permit`] judges it.
#[derive(Debug, Clone, Copy)]
pub struct Call<'c> {
    /// The capability asked.
    pub capability: &'c str,
    /// The operation asked of it.
    pub operation: &'c str,
    /// The JSON it posts.
    pub asked: &'c str,
}

/// Who judges each call to an adapter before it leaves, and its answer before the caller
/// reads it.
pub trait Permit: Send + Sync {
    /// What `call` posts in place of what it asked, or nothing where it goes as it is.
    ///
    /// # Errors
    ///
    /// Why it may not be asked, in which case nothing is sent.
    fn asking(&self, call: Call<'_>) -> Result<Option<String>, String>;

    /// What the caller reads in place of the JSON `answer`, or nothing where it reads that.
    ///
    /// # Errors
    ///
    /// Why the answer may not be read, though the call was made.
    fn answering(&self, call: Call<'_>, answer: &str) -> Result<Option<String>, String>;

    /// `call` was let through and nothing came of it: no connection was made to the adapter,
    /// or it answered that it never does what was asked.
    fn untaken(&self, _call: Call<'_>) {}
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
    witness: Arc<dyn Witness>,
    permit: Option<Arc<dyn Permit>>,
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
    /// The adapter at `base`, named `service`, asked under `key`.
    #[must_use]
    pub fn new(
        http: Arc<dyn Http>,
        base: impl Into<String>,
        service: impl Into<String>,
        key: impl Into<String>,
    ) -> Self {
        Self {
            http,
            base: base.into(),
            key: key.into(),
            service: service.into(),
            witness: Arc::new(Unwitnessed),
            permit: None,
        }
    }

    /// The same adapter, with what it answers outside its contract told to `witness`.
    #[must_use]
    pub fn witnessed_by(mut self, witness: Arc<dyn Witness>) -> Self {
        self.witness = witness;
        self
    }

    /// The same adapter, asked only what `permit` does not withhold.
    #[must_use]
    pub fn permitted_by(mut self, permit: Arc<dyn Permit>) -> Self {
        self.permit = Some(permit);
        self
    }

    /// The service the manifest names this adapter.
    #[must_use]
    pub fn service(&self) -> &str {
        &self.service
    }

    /// Ask `operation` of `capability`'s `major`, and read the answer as `R`.
    ///
    /// # Errors
    ///
    /// [`Failure::Unavailable`] where the adapter refused the connection or cannot be
    /// reached; the failure a declared refusal names; [`Failure::Unauthorised`] where the
    /// adapter refused the key; [`Failure::Refused`] for an answer outside the contract, and
    /// where the adapter took the call and gave no whole answer;
    /// [`Failure::LeftToOperator`] for a call its permit withholds, which is never sent.
    pub async fn call<A, R>(
        &self,
        capability: &str,
        major: u32,
        operation: &str,
        bounds: Bounds,
        asked: &A,
    ) -> Result<R, Failure>
    where
        A: serde::Serialize + Sync,
        R: serde::de::DeserializeOwned,
    {
        let path = crate::path(capability, major, operation);
        let written = serde_json::to_string(asked).map_err(|why| self.refused(&why.to_string()))?;
        let call = Call {
            capability,
            operation,
            asked: &written,
        };
        let posted = self.permitted(call)?.unwrap_or_else(|| written.clone());
        let fetched = self
            .exchange(Method::Post, &path, Some(posted), bounds, true)
            .await
            .inspect_err(|failure| {
                self.untaken(call, matches!(failure, Failure::Unavailable { .. }));
            })?;
        let answer = self
            .answer(operation, &fetched)
            .inspect_err(|failure| self.untaken(call, never_done(failure)))?;
        let read = self.read_as(call, answer)?;
        serde_json::from_str(read.as_deref().unwrap_or(answer))
            .map_err(|why| self.outside(operation, &format!("the answer did not read: {why}")))
    }

    /// What `call` posts in place of what it asked, where its permit lets it be sent.
    fn permitted(&self, call: Call<'_>) -> Result<Option<String>, Failure> {
        let Some(permit) = &self.permit else {
            return Ok(None);
        };
        permit
            .asking(call)
            .map_err(|detail| Failure::LeftToOperator {
                service: self.service.clone(),
                detail,
            })
    }

    /// Tell the permit that nothing came of `call`, where `nothing` did.
    fn untaken(&self, call: Call<'_>, nothing: bool) {
        if let Some(permit) = self.permit.as_ref().filter(|_| nothing) {
            permit.untaken(call);
        }
    }

    /// What the caller of `call` reads in place of `answer`, where its permit says.
    fn read_as(&self, call: Call<'_>, answer: &str) -> Result<Option<String>, Failure> {
        let Some(permit) = &self.permit else {
            return Ok(None);
        };
        permit
            .answering(call, answer)
            .map_err(|why| self.refused(&why))
    }

    /// What the adapter says it is: the contracts it speaks and the upstream releases it
    /// supports.
    ///
    /// # Errors
    ///
    /// As [`Self::call`].
    pub async fn about(&self) -> Result<crate::adapter::About, Failure> {
        self.own(&crate::adapter::about_path(), ABOUT).await
    }

    /// Whether the adapter says its upstream answers.
    ///
    /// # Errors
    ///
    /// As [`Self::call`].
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
        let answer = self.answer(name, &fetched)?;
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

    /// The JSON one response answers with, if it is an answer the contract declares.
    fn answer<'r>(&self, operation: &str, fetched: &'r Fetched) -> Result<&'r str, Failure> {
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
                Ok(refusal) if refusal.kind.status() == status => {
                    if refusal.kind == wire::Kind::Unauthorised {
                        self.witness.credential_refused(operation);
                    }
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

/// Whether an adapter that answered `failure` never does what it was asked. One whose server
/// does not answer says that it is unavailable, which leaves open what became of the call.
const fn never_done(failure: &Failure) -> bool {
    matches!(
        failure,
        Failure::Unsupported { .. } | Failure::Disallowed { .. }
    )
}

/// Whether a response declares itself a problem document.
fn is_problem(fetched: &Fetched) -> bool {
    fetched
        .header("content-type")
        .is_some_and(|kind| kind.starts_with(wire::PROBLEM))
}

#[cfg(test)]
mod tests;
