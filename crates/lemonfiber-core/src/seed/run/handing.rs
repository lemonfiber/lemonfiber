//! The key a request service finishes its setup with where the media server is spoken to
//! in its own API: the gate token for the server's route where the request gate answers
//! for the server, and otherwise a key the server mints, filed under the name the request
//! service files its own under.
//!
//! Each is made only once the request service is found not yet set up, and kept or
//! withdrawn by whether it took it.

use std::sync::{Arc, Mutex};

use lemonfiber_contract::capabilities::media::serve;

use super::tokens::{Kept, Presented};
use super::Ctx;
use crate::app::targets::MediaServer;
use crate::ports::service::{Admitted, Credential, Failure, Requests};
use crate::seed::{Handing, State};
use crate::wiring::{Filler, Fillers};

/// What `requests`, the request service `asker` is, finishes its setup with: the gate
/// token for `server`'s route where `gate` says the gate answers for it, and otherwise a
/// key `server` mints.
pub(super) fn handing<'a>(
    ctx: &'a Ctx,
    fillers: &'a Fillers,
    server: &'a MediaServer,
    asker: &'a Filler,
    requests: &'a dyn Requests,
    gate: bool,
) -> Box<dyn Keying + 'a> {
    if gate {
        Box::new(Gated {
            ctx,
            fillers,
            route: server.id(),
            held: Mutex::new(None),
        })
    } else {
        Box::new(Minted {
            ctx,
            server,
            asker,
            requests,
            held: Mutex::new(None),
        })
    }
}

/// What makes the credential a request service is handed as a key.
#[async_trait::async_trait]
pub(super) trait Keying: Handing {
    /// The key.
    ///
    /// # Errors
    ///
    /// The state the identity rests in where none could be made.
    async fn key(&self) -> Result<String, State>;
}

/// The gate token for one route, handed to the gate beside what it admits.
struct Gated<'a> {
    ctx: &'a Ctx,
    fillers: &'a Fillers,
    route: &'a str,
    held: Mutex<Option<Widened>>,
}

/// A token the gate was handed beside what it admitted before.
struct Widened {
    kept: Kept,
    admitting: Vec<Admitted>,
    presented: Presented,
}

#[async_trait::async_trait]
impl Keying for Gated<'_> {
    async fn key(&self) -> Result<String, State> {
        let kept = Kept::read(self.ctx, self.fillers)
            .await
            .ok_or_else(|| failed(super::tokens::UNASKED))?;
        let token = crate::secret::generate(self.ctx.seams.random.as_ref())
            .ok_or_else(|| failed(crate::secret::NO_RANDOMNESS_FOR_TOKEN))?;
        let presented = Presented {
            route: self.route.to_owned(),
            token: token.clone(),
        };
        let admitting = kept
            .beside(std::slice::from_ref(&presented))
            .await
            .map_err(|reason| failed(&Kept::unwritten(&reason)))?;
        put(
            &self.held,
            Widened {
                kept,
                admitting,
                presented,
            },
        );
        Ok(token)
    }
}

#[async_trait::async_trait]
impl Handing for Gated<'_> {
    async fn made(&self) -> Result<Option<Credential>, State> {
        Ok(Some(Credential::ApiKey(self.key().await?)))
    }

    async fn kept(&self, took: bool) -> Result<(), State> {
        let Some(handed) = taken(&self.held) else {
            return Ok(());
        };
        let presented = std::slice::from_ref(&handed.presented);
        let done = if took {
            handed
                .kept
                .only(&handed.admitting, presented, &[true])
                .await
        } else {
            handed.kept.restore().await
        };
        done.map_err(|reason| failed(&Kept::unwritten(&reason)))
    }
}

/// A key the media server mints, filed under the name the request service files its own
/// under.
struct Minted<'a> {
    ctx: &'a Ctx,
    server: &'a MediaServer,
    asker: &'a Filler,
    requests: &'a dyn Requests,
    held: Mutex<Option<Filed>>,
}

/// A key minted under a name, and the server that minted it.
struct Filed {
    client: Arc<dyn serve::Fills>,
    name: String,
    key: String,
}

#[async_trait::async_trait]
impl Keying for Minted<'_> {
    async fn key(&self) -> Result<String, State> {
        let name = match self.requests.minted_as().await {
            Ok(name) if !name.trim().is_empty() && !crate::app_keys::is_ours(&name) => name,
            Ok(_) | Err(Failure::Unsupported { .. }) => return Err(unnamed(self.asker)),
            Err(failure) => return Err(crate::seed::unreached(&failure)),
        };
        let client = self
            .server
            .administering(self.ctx)
            .await
            .ok_or_else(|| unkeyed(self.server))?;
        let key = super::minted::mint(client.as_ref(), &name).await?;
        put(
            &self.held,
            Filed {
                client,
                name,
                key: key.clone(),
            },
        );
        Ok(key)
    }
}

#[async_trait::async_trait]
impl Handing for Minted<'_> {
    async fn made(&self) -> Result<Option<Credential>, State> {
        Ok(Some(Credential::ApiKey(self.key().await?)))
    }

    async fn kept(&self, took: bool) -> Result<(), State> {
        let Some(filed) = taken(&self.held) else {
            return Ok(());
        };
        let client = filed.client.as_ref();
        if !took {
            return client
                .revoke(&filed.key)
                .await
                .map_err(|failure| crate::seed::unreached(&failure));
        }
        let stale: Vec<String> = client
            .filed_as(&filed.name)
            .await
            .map_err(|failure| crate::seed::unreached(&failure))?
            .into_iter()
            .filter(|key| *key != filed.key)
            .collect();
        match super::minted::revoking(client, &stale).await {
            State::Wired => Ok(()),
            unrevoked => Err(unrevoked),
        }
    }
}

/// `value` held until it is taken.
fn put<T>(held: &Mutex<Option<T>>, value: T) {
    if let Ok(mut slot) = held.lock() {
        *slot = Some(value);
    }
}

/// What was held, taken out.
fn taken<T>(held: &Mutex<Option<T>>) -> Option<T> {
    held.lock().ok().and_then(|mut slot| slot.take())
}

/// A setup that could not be finished, for `detail`.
fn failed(detail: &str) -> State {
    State::Failed {
        detail: detail.to_owned(),
    }
}

/// What is said where the request service names no key of its own to mint one under.
fn unnamed(asker: &Filler) -> State {
    State::Skipped {
        reason: format!(
            "{} names no key it files on the media server, so lemonfiber has no name to mint \
             it one under and its setup is not finished",
            asker.name
        ),
    }
}

/// What is said where the media server cannot be asked to mint a key.
fn unkeyed(server: &MediaServer) -> State {
    State::Skipped {
        reason: format!(
            "{} cannot be asked to mint keys over its contract, so the request service's setup \
             is not finished",
            server.name()
        ),
    }
}
