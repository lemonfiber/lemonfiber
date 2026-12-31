//! An upstream reached over the HTTP port, and what to call it when something goes wrong:
//! a transport failure as the upstream not answering, a refused credential as one, and any
//! other answer that cannot be used as a refusal in the upstream's own words, withheld and
//! shortened.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::wire::UNREPEATED;
use lemonfiber_ports::http::{Http, Request, Response};
use lemonfiber_ports::service::Failure;

use crate::guarding::{is_guarded, own, reason, said, sentence, Part};
use crate::presented;
use crate::signing::Held;

/// The most of an upstream's own words a refusal carries.
const DETAIL_LIMIT: usize = 200;

/// What stands where the middle of a long refusal was cut.
const MARKER: &str = "...";

/// The fields of a JSON answer an upstream says what went wrong in.
const SAID_IN: [&str; 2] = ["message", "error"];

/// Render form fields as an `application/x-www-form-urlencoded` query.
#[must_use]
pub fn form_encoded(fields: &[(&str, &str)]) -> String {
    let mut form = form_urlencoded::Serializer::new(String::new());
    for (name, value) in fields {
        form.append_pair(name, value);
    }
    form.finish()
}

/// A service reached over the HTTP port, and what to call it when something goes wrong.
pub struct Endpoint {
    http: Arc<dyn Http>,
    base: String,
    service: String,
}

impl Endpoint {
    /// An endpoint for `service`, reached at `base` over `http`.
    pub fn new(http: Arc<dyn Http>, base: impl Into<String>, service: impl Into<String>) -> Self {
        Self {
            http,
            base: base.into(),
            service: service.into(),
        }
    }

    /// A URL for `path` under the base, the base's trailing slash dropped.
    #[must_use]
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base.trim_end_matches('/'))
    }

    /// Send a request, a transport failure read as the service not answering. What it presents in
    /// its headers and its address is left out of a refusal of the operation under way.
    ///
    /// # Errors
    ///
    /// [`Failure::Unavailable`] where nothing answered.
    pub async fn send(&self, request: &Request) -> Result<Response, Failure> {
        presented::request(request);
        self.http
            .send(request)
            .await
            .map_err(|_| self.unavailable())
    }

    /// Send a request that carries a secret, as a sign-in does. An answer that is no success
    /// comes back without its body, so that nothing it repeats of the secret is passed on.
    ///
    /// An operation a secret crosses in by its contract needs it for nothing: whatever the upstream
    /// says in one is left out of its refusal.
    ///
    /// # Errors
    ///
    /// As [`Self::send`].
    pub async fn hand(&self, request: &Request) -> Result<Response, Failure> {
        let mut response = self.send(request).await?;
        if !response.is_success() {
            response.body.clear();
        }
        Ok(response)
    }

    /// The upstream not answering.
    fn unavailable(&self) -> Failure {
        Failure::Unavailable {
            service: self.service.clone(),
        }
    }

    /// A non-success response: a refused credential, a service not answering yet or not
    /// answering this caller for now, or an answer that cannot be used.
    #[must_use]
    pub fn refusal(&self, response: &Response) -> Failure {
        match response.status {
            401 | 403 => self.unauthorised(),
            429 | 503 => self.unavailable(),
            _ => self.refused(&describe(response)),
        }
    }

    /// A rejected credential, blamed on the service.
    #[must_use]
    pub fn unauthorised(&self) -> Failure {
        Failure::Unauthorised {
            service: self.service.clone(),
        }
    }

    /// Why the upstream was not signed in to: a credential it refused earlier, that it is not
    /// answering this caller for now, or that it was not shown one, which is no refusal of it.
    #[must_use]
    pub fn held(&self, held: Held) -> Failure {
        match held {
            Held::Refused => Failure::Remembered {
                service: self.service.clone(),
            },
            Held::Shut | Held::TooOften => self.unavailable(),
            Held::Full { clears_in } => self.refused(&said(full(&self.service, clears_in))),
        }
    }

    /// An answer that arrived and could not be used, for `detail`.
    #[must_use]
    pub fn refused(&self, detail: &str) -> Failure {
        Failure::Refused {
            service: self.service.clone(),
            detail: detail.to_owned(),
        }
    }

    /// A refusal for `why`, in the adapter's own words, which an operation a secret crosses
    /// in passes on.
    #[must_use]
    pub fn refused_itself(&self, why: &'static str) -> Failure {
        self.refused(&own(why))
    }

    /// A refusal for the sentence `parts` make together, each written into the adapter.
    #[must_use]
    pub fn refused_in_parts(&self, parts: &[&'static str]) -> Failure {
        self.refused(&said(parts.concat()))
    }

    /// A refusal for the sentence `parts` make together: words, numbers, and names the operation
    /// was asked with.
    #[must_use]
    pub fn refused_saying(&self, parts: &[Part<'_>]) -> Failure {
        self.refused(&sentence(parts))
    }

    /// A refusal of `what` because of `why`, a failure met on the way: its reason where the
    /// adapter said it as its own or lemonfiber words it, and that it is left out otherwise.
    #[must_use]
    pub fn refused_after(&self, what: &'static str, why: &Failure) -> Failure {
        self.refused(&said(format!("{what}: {}", reason(why))))
    }

    /// A refusal of `what` because of `why`, an error on the adapter's own machine, by its kind
    /// alone.
    #[must_use]
    pub fn refused_by_the_machine(&self, what: &'static str, why: &std::io::Error) -> Failure {
        self.refused(&said(format!("{what}: {}", why.kind())))
    }

    /// A refusal of `what`, for the first of the reasons `known` that `answered`, what the
    /// upstream said, holds. Where it holds none, only that why is left out.
    #[must_use]
    pub fn refused_for(
        &self,
        what: &'static str,
        answered: &str,
        known: &[&'static str],
    ) -> Failure {
        let why = known
            .iter()
            .find(|reason| answered.contains(**reason))
            .unwrap_or(&UNREPEATED);
        self.refused(&said(format!("{what}: {why}")))
    }

    /// Nothing where the response succeeded, the refusal its status amounts to otherwise.
    ///
    /// # Errors
    ///
    /// The refusal a status other than a success amounts to.
    pub fn expect_success(&self, response: &Response) -> Result<(), Failure> {
        if response.is_success() {
            Ok(())
        } else {
            Err(self.refusal(response))
        }
    }

    /// A JSON body read as `T`, a body that does not parse named by `what`, which holds nothing
    /// the upstream said.
    ///
    /// # Errors
    ///
    /// The refusal a status other than a success amounts to, or one naming `what` where
    /// the body is not a `T`.
    pub fn decode<T: serde::de::DeserializeOwned>(
        &self,
        response: &Response,
        what: &str,
    ) -> Result<T, Failure> {
        if !response.is_success() {
            return Err(self.refusal(response));
        }
        serde_json::from_str(&response.body).map_err(|err| {
            self.refused(&said(format!(
                "{what}: the answer is not in the shape expected at line {} column {}",
                err.line(),
                err.column()
            )))
        })
    }
}

/// A non-success response as a refusal's detail: the service's own words, withheld and
/// then shortened, or its status alone where it said none. From a JSON answer only the
/// words it says under `message` or `error` are taken, never the fields beside them. In an
/// operation a secret crosses in, its status and that the rest is left out.
#[must_use]
pub fn describe(response: &Response) -> String {
    if is_guarded() {
        return said(format!("HTTP {}: {UNREPEATED}", response.status));
    }
    let said = match serde_json::from_str::<serde_json::Value>(&response.body) {
        Ok(answer) => SAID_IN
            .iter()
            .find_map(|field| answer.get(field).and_then(serde_json::Value::as_str))
            .unwrap_or_default()
            .to_owned(),
        Err(_) => response.body.clone(),
    };
    let body = lemonfiber_error::withheld::withheld_text(said.trim());
    let body = body.trim();
    if body.is_empty() {
        format!("HTTP {}", response.status)
    } else {
        format!("HTTP {}: {}", response.status, fitted(body, DETAIL_LIMIT))
    }
}

/// `text` cut to `width` characters around its middle.
fn fitted(text: &str, width: usize) -> String {
    let counted = text.chars().count();
    if counted <= width {
        return text.to_owned();
    }
    let keep = width.saturating_sub(MARKER.len());
    let tail = keep / 2;
    let head = keep - tail;
    let front: String = text.chars().take(head).collect();
    let back: String = text.chars().skip(counted - tail).collect();
    format!("{front}{MARKER}{back}")
}

/// What is said of an account `service` was not shown, since one more it refuses could shut
/// lemonfiber out, there being room for it in `clears_in`.
fn full(service: &str, clears_in: Option<Duration>) -> String {
    let until = match clears_in {
        Some(wait) if wait <= A_FEW_HOURS => {
            format!("Try again in {} minutes", wait.as_secs().div_ceil(60))
        }
        Some(wait) => format!("Try again in {} hours", wait.as_secs().div_ceil(60 * 60)),
        None => format!("Start {service} again with its adapter, then try again"),
    };
    format!(
        "{service} was not asked about this account, so whether it takes it is not known: it \
         refused others, and shuts lemonfiber out once it refuses one more. {until}"
    )
}

const A_FEW_HOURS: Duration = Duration::from_secs(2 * 60 * 60);

#[cfg(test)]
mod tests;
