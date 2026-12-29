//! The client of one server of the Jellyfin family, which lemonfiber holds an
//! administrator's account on rather than a key, each server told apart by its
//! [`Dialect`].

use std::marker::PhantomData;
use std::sync::Arc;

use lemonfiber_adapter_kit::endpoint::Endpoint;
use lemonfiber_ports::http::{Fetched, Http, Method, Request, Response, JSON};
use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::Failure;
use serde::Deserialize;

use crate::credential::{Credential, Holding};
use crate::sessions::Sessions;

/// Where a server signs an account in by its name and password.
pub const SIGN_IN: &str = "/Users/AuthenticateByName";

/// Where a server says which server it is to anybody.
pub const PUBLIC_INFO: &str = "/System/Info/Public";

/// The device the adapter signs its administrator in as.
pub const ADAPTER_DEVICE: &str = "lemonfiber";

/// The device an adapter sets its administrator up and changes its password as, so that
/// signing in for it ends no session [`ADAPTER_DEVICE`] holds, and the other way around.
pub const SETUP_DEVICE: &str = "lemonfiber-setup";

/// The answers that refuse the session a request carried.
const REFUSED: [u16; 2] = [401, 403];

/// What one server of the family says in words of its own.
pub trait Dialect: Send + Sync + 'static {
    /// What every failure is blamed on.
    const SERVICE: &str;

    /// The server as its project names it, in what a refusal says.
    const NAME: &str;

    /// The header a sign-in names its client and device in.
    const SIGNING_IN_HEADER: &str;

    /// The header a session's token is carried in.
    const TOKEN_HEADER: &str;

    /// What a sign-in from `device` says in [`Dialect::SIGNING_IN_HEADER`].
    fn signing_in(device: &str) -> String;

    /// What a request carrying `token` says in [`Dialect::TOKEN_HEADER`].
    fn carrying(token: &str) -> String;

    /// Whether `id`, the account a sign-in opened a session for, is one the server
    /// could hold.
    fn an_account(id: &str) -> bool;

    /// Whether `body`, the server's public information, says the server itself answers.
    fn answering(body: &str) -> bool;
}

/// A session a sign-in opened: its token, and the account it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// The token every request of the session carries.
    pub token: String,
    /// The account it was opened for.
    pub user: String,
}

/// A client for one server, signing in as the administrator whose credential it holds.
pub struct Server<D> {
    endpoint: Endpoint,
    http: Arc<dyn Http>,
    held: Arc<dyn Holding>,
    sessions: Sessions,
    dialect: PhantomData<D>,
}

impl<D: Dialect> Server<D> {
    /// The server reached at `base` over `http`, signed in to with what `held` supplies.
    #[must_use]
    pub fn new(http: Arc<dyn Http>, base: impl Into<String>, held: Arc<dyn Holding>) -> Self {
        Self {
            endpoint: Endpoint::new(Arc::clone(&http), base, D::SERVICE),
            http,
            held,
            sessions: Sessions::default(),
            dialect: PhantomData,
        }
    }

    /// The endpoint every request is sent through.
    #[must_use]
    pub const fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// Whether the server itself answers its public information, as its dialect reads it.
    pub async fn answers(&self) -> bool {
        self.endpoint
            .send(&self.request(Method::Get, PUBLIC_INFO, None))
            .await
            .is_ok_and(|response| response.is_success() && D::answering(&response.body))
    }

    /// A request to `path`, its body declared as JSON where there is one.
    #[must_use]
    pub fn request(&self, method: Method, path: &str, body: Option<String>) -> Request {
        Request {
            method,
            url: self.endpoint.url(path),
            headers: body
                .as_ref()
                .map(|_| ("Content-Type".to_owned(), JSON.to_owned()))
                .into_iter()
                .collect(),
            body,
            pinned: None,
            deadline: None,
        }
    }

    /// `request`, carrying the session `token`.
    #[must_use]
    pub fn carried(request: &Request, token: &str) -> Request {
        let mut carried = request.clone();
        carried
            .headers
            .push((D::TOKEN_HEADER.to_owned(), D::carrying(token)));
        carried
    }

    /// Send `request` and read its body as bytes, holding no more than `most`.
    ///
    /// # Errors
    ///
    /// [`Failure::Unavailable`] where nothing answered.
    pub async fn fetch(&self, request: &Request, most: usize) -> Result<Fetched, Failure> {
        self.http
            .fetch(request, most)
            .await
            .map_err(|_| Failure::Unavailable {
                service: D::SERVICE.to_owned(),
            })
    }

    /// The administrator's credential held now.
    ///
    /// # Errors
    ///
    /// A refusal saying why none is held.
    pub fn credential(&self) -> Result<Credential, Failure> {
        self.held.credential().map_err(|why| {
            self.endpoint.refused(&format!(
                "this adapter holds no credential for {}: {why}",
                D::NAME
            ))
        })
    }

    /// `path` asked as the administrator, signing in again where the session held is
    /// refused.
    ///
    /// # Errors
    ///
    /// Where no credential is held, the sign-in is refused, or nothing answers.
    pub async fn as_admin(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
    ) -> Result<Response, Failure> {
        self.as_admin_naming(method, |_| path.to_owned(), body)
            .await
    }

    /// The path `path` names for the administrator's own account asked as that
    /// administrator, signing in again where the session held is refused.
    ///
    /// # Errors
    ///
    /// Where no credential is held, the sign-in is refused, or nothing answers.
    pub async fn as_admin_naming(
        &self,
        method: Method,
        path: impl Fn(&str) -> String + Send + Sync,
        body: Option<String>,
    ) -> Result<Response, Failure> {
        let credential = self.credential()?;
        let session = self.session(&credential, None).await?;
        let response = self.asked_as(&session, method, &path, body.clone()).await?;
        if !REFUSED.contains(&response.status) {
            return Ok(response);
        }
        let session = self.session(&credential, Some(&session.token)).await?;
        self.asked_as(&session, method, &path, body).await
    }

    /// The session held for `credential`, or the one a sign-in opens where none is held but
    /// the one `refused` names. Only one caller signs in at a time, since a server that takes
    /// a second sign-in from one device ends the session of the first.
    async fn session(
        &self,
        credential: &Credential,
        refused: Option<&str>,
    ) -> Result<Opened, Failure> {
        let _signing_in = self.sessions.signing_in().await;
        if let Some(held) = self.sessions.held(credential) {
            if refused != Some(held.token.as_str()) {
                return Ok(held);
            }
        }
        let session = self.signed_in(credential, ADAPTER_DEVICE).await?;
        self.sessions.keep(credential, &session);
        Ok(session)
    }

    /// The path `path` names for the account of `session`, asked as that account.
    async fn asked_as(
        &self,
        session: &Opened,
        method: Method,
        path: &(impl Fn(&str) -> String + Send + Sync),
        body: Option<String>,
    ) -> Result<Response, Failure> {
        let request = self.request(method, &path(&session.user), body);
        self.endpoint
            .send(&Self::carried(&request, &session.token))
            .await
    }

    /// The session signing in with `credential` from `device` opens.
    ///
    /// # Errors
    ///
    /// Where the sign-in is refused, opens no session, names no account the server could
    /// hold, or nothing answers.
    pub async fn signed_in(
        &self,
        credential: &Credential,
        device: &str,
    ) -> Result<Opened, Failure> {
        let body =
            serde_json::json!({ "Username": credential.username, "Pw": credential.password })
                .to_string();
        let mut request = self.request(Method::Post, SIGN_IN, Some(body));
        request
            .headers
            .push((D::SIGNING_IN_HEADER.to_owned(), D::signing_in(device)));
        let response = self.endpoint.send(&request).await?;
        let session: Session = self
            .endpoint
            .decode(&response, "the sign-in was not accepted")?;
        if session.access_token.is_empty() {
            return Err(self.endpoint.refused("the sign-in opened no session"));
        }
        if !D::an_account(&session.user.id) {
            return Err(self.endpoint.refused(&format!(
                "the sign-in named no account {} could hold",
                D::NAME
            )));
        }
        Ok(Opened {
            token: session.access_token,
            user: session.user.id,
        })
    }

    /// A value the server could not hold, named by `what`.
    #[must_use]
    pub fn misshapen(&self, what: &str) -> Failure {
        self.endpoint
            .refused(&format!("that is not {what} {} could hold", D::NAME))
    }

    /// What the server does not offer at all, for `detail`.
    #[must_use]
    pub fn unsupported(detail: &str) -> Failure {
        Failure::Unsupported {
            service: D::SERVICE.to_owned(),
            detail: detail.to_owned(),
        }
    }
}

#[derive(Deserialize)]
struct Session {
    #[serde(rename = "AccessToken", default)]
    access_token: String,
    #[serde(rename = "User", default)]
    user: SessionUser,
}

#[derive(Deserialize, Default)]
struct SessionUser {
    #[serde(rename = "Id", default)]
    id: String,
}

/// A moment a server wrote, where it wrote one that reads as an instant: its
/// `0001-01-01` for never, and text that names no instant, read as none.
///
/// # Errors
///
/// Where the value is neither text nor absent.
pub fn moment<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<lemonfiber_ports::Instant>, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?
        .as_deref()
        .and_then(lemonfiber_ports::Instant::from_service_text)
        .filter(|at| at.seconds() > 0))
}

/// The item type a server files a title of `kind` under.
#[must_use]
pub const fn item_type(kind: Kind) -> &'static str {
    match kind {
        Kind::Tv => "Series",
        Kind::Movies => "Movie",
    }
}

#[cfg(test)]
mod tests;
