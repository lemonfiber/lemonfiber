//! Which media server holds the decline service's key, written down as it is handed out, so one
//! left at a server the household moved away from is never forgotten.
//!
//! The key administers the whole media server. Where the server before does not give it up, or
//! does not answer, the key may go on working there, so it stays on record until it is seen to
//! be gone.

use serde::{Deserialize, Serialize};

use super::targets::{declined_before, MediaServer};
use super::Ctx;
use crate::app_keys::DECLINE_APP;
use crate::config::paths::KEYS_HANDED as RECORD;
use crate::error::Problem;
use crate::instant::Instant;
use crate::ports::service::AppKeys;
use crate::seed::run::decline::named_by;
use crate::wiring::Fillers;

/// One key of the decline service's, and the media server that holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Handed {
    /// The id of the media server.
    pub(crate) server: String,
    /// What that server is called in front of an operator.
    pub(crate) name: String,
    /// The key's SHA-256.
    pub(crate) hash: String,
    /// When it was handed out.
    pub(crate) at: Instant,
}

/// Every key of the decline service's that is not known to be gone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KeysHanded {
    /// Each of them.
    #[serde(default)]
    pub(crate) keys: Vec<Handed>,
}

/// How a key stands at the server it was handed out for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stands {
    /// The server does not hold it any more.
    Gone,
    /// The server may hold it, or holds it, as this says.
    Left(String),
}

/// Every key on record.
///
/// # Errors
///
/// Where the record is there and cannot be read.
pub(crate) fn on_record(ctx: &Ctx) -> Result<Vec<Handed>, Box<Problem>> {
    let path = super::targets::beside_env(ctx, RECORD);
    super::record::read::<KeysHanded>(path.as_deref()).map(|held| held.keys)
}

/// Write down that `server` may hold the key whose SHA-256 is `hash`, beside any other there:
/// before it is handed over, so a run cut off right after leaves none that nobody knows of.
///
/// # Errors
///
/// Where it cannot be written, and then the key is not to be handed over.
pub(crate) fn added(ctx: &Ctx, server: &MediaServer, hash: &str) -> Result<(), Box<Problem>> {
    let now = ctx.stamp();
    super::record::changed(ctx, RECORD, &mut |held: &mut KeysHanded| {
        let is_known = |one: &Handed| one.server == server.id() && one.hash == hash;
        if !held.keys.iter().any(is_known) {
            held.keys.push(handed(server, hash, now));
        }
    })
}

/// The key whose SHA-256 is `hash`, handed out `at` that moment for `server`.
fn handed(server: &MediaServer, hash: &str, at: Instant) -> Handed {
    Handed {
        server: server.id().to_owned(),
        name: server.name().to_owned(),
        hash: hash.to_owned(),
        at,
    }
}

/// Write down that `server` holds the key whose SHA-256 is `hash` and no other, once every other
/// there was revoked.
///
/// # Errors
///
/// Where it cannot be written.
pub(crate) fn noted(ctx: &Ctx, server: &MediaServer, hash: &str) -> Result<(), Box<Problem>> {
    let now = ctx.stamp();
    super::record::changed(ctx, RECORD, &mut |held: &mut KeysHanded| {
        held.keys
            .retain(|one| one.server != server.id() || one.hash == hash);
        if held.keys.iter().all(|one| one.server != server.id()) {
            held.keys.push(handed(server, hash, now));
        }
    })
}

/// Take what `server` held off the record, now that it is gone.
///
/// # Errors
///
/// Where it cannot be written.
pub(crate) fn forgotten(ctx: &Ctx, server: &str) -> Result<(), Box<Problem>> {
    super::record::changed(ctx, RECORD, &mut |held: &mut KeysHanded| {
        held.keys.retain(|one| one.server != server);
    })
}

/// How `one` stands at its server, which is not `in_use`, the one the service acts on now.
pub(crate) async fn stands(
    ctx: &Ctx,
    fillers: &Fillers,
    one: &Handed,
    in_use: Option<&MediaServer>,
) -> Stands {
    let before = declined_before(fillers, in_use);
    let Some(server) = before.iter().find(|server| server.id() == one.server) else {
        return Stands::Left(format!("{} is not part of the stack any more", one.name));
    };
    match server.administering(ctx).await {
        Some(client) => stands_at(client.as_ref(), one).await,
        None => Stands::Left(unread(&one.name)),
    }
}

/// How `one` stands at its server, asked as `client`.
///
/// It is gone only once the server is seen to hold nothing under that name at all: neither a key
/// it lists, which may be one that was put in this one's place, nor one it holds without its own
/// plugin knowing of it, which it does not list.
async fn stands_at(client: &dyn AppKeys, one: &Handed) -> Stands {
    let name = &one.name;
    let Ok(filed) = client.filed_as(DECLINE_APP).await else {
        return Stands::Left(unread(name));
    };
    if named_by(&filed, &one.hash).is_some() {
        return Stands::Left(format!("{name} still holds it"));
    }
    if !filed.is_empty() {
        return Stands::Left(format!(
            "{name} still holds another key called {DECLINE_APP}"
        ));
    }
    match client.astray(DECLINE_APP).await {
        Ok(others) if others.is_empty() => Stands::Gone,
        Ok(_) => Stands::Left(format!(
            "{name} holds a key called {DECLINE_APP} that lemonfiber does not know any more"
        )),
        Err(_) => Stands::Left(format!(
            "{name} does not say whether it holds a key called {DECLINE_APP}"
        )),
    }
}

/// Why nothing is known of the server called `name`.
fn unread(name: &str) -> String {
    format!("lemonfiber cannot read the keys of {name} now")
}

/// What an operator does at the server called `name` to take the key out by hand.
pub(crate) fn by_hand(name: &str) -> String {
    format!(
        "Sign in to {name} itself as an administrator, and remove the key called {DECLINE_APP} \
         from its list of API keys"
    )
}
