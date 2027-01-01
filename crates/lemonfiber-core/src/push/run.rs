//! Registering, listing and removing push endpoints, and waking them.
//!
//! Reading the stack only says what is owed: each endpoint's delivery runs on its own, so an
//! endpoint that hangs costs that read nothing, and what is owed behind it is bounded.
//!
//! Every registration and removal is journaled by name alone, an endpoint's distributor
//! answering that it is gone among them. Nothing reverses one: only the phone holds what a
//! registration is made from.

use std::path::{Path, PathBuf};
use std::time::Duration;

use lunarlight_webpush::Kind as Unwritten;

pub use super::waking::Waking;
use super::{FILE, Kept, Listed, Listing, PushKey, Record, Registered, request};
use crate::alert::Alert;
use crate::app::{Ctx, Outcome};
use crate::config::REACH_WAKING_KEY;
use crate::config::store::Failure;
use crate::error::codes::push::{
    BROWSER_PUSH_OFF, NOT_A_PUSH_NAME, PUSH_KEYS_UNREADABLE, PUSH_NAME_TAKEN, PUSH_NOT_HTTPS,
    PUSH_NOT_REGISTERED,
};
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::journal::{Change, Kind};
use crate::keys::names_a_key;

/// What the endpoint's distributor is asked to hold a message for, in seconds, and how long
/// what a wake said can be read back: a day, as long as a returning stream is replayed.
pub(super) const HELD_FOR: u64 = 86_400;

/// How long one endpoint is waited for on one message.
pub const WAITED_FOR: Duration = Duration::from_secs(10);

/// The most messages an endpoint is owed: as many alerts as a returning stream replays.
pub(super) const MOST_OWED: usize = crate::alert::KEPT;

/// The operation every journal entry about a push endpoint is written under.
const OPERATION: &str = "push-endpoint";

/// What was asked of the push endpoints.
#[derive(Clone, PartialEq, Eq)]
pub enum Asked {
    /// Register an endpoint under a name.
    Register {
        /// What to call it.
        name: String,
        /// The `https` address its distributor gave.
        endpoint: String,
        /// The phone's `WebPush` public key, in base64url.
        p256dh: String,
        /// The phone's `WebPush` secret, in base64url.
        auth: String,
        /// The member registering their own phone, by their account's id.
        owner: Option<String>,
    },
    /// List the endpoints, or a member's own.
    List {
        /// The member listing their own, by their account's id.
        owner: Option<String>,
    },
    /// Remove the endpoint holding a name, which a member may only do to their own.
    Remove {
        /// The endpoint's name.
        name: String,
        /// The member removing their own, by their account's id.
        owner: Option<String>,
    },
    /// The phone's word that a wake arrived, by the id it carried.
    Woken {
        /// The endpoint's name.
        name: String,
        /// The id the wake carried.
        id: String,
        /// The member whose own phone it is, by their account's id.
        owner: Option<String>,
    },
    /// The public half of the key every wake is signed with, for a browser to subscribe
    /// with.
    Key {
        /// The member asking, by their account's id, who is answered only while browsers
        /// are woken.
        owner: Option<String>,
    },
    /// What a wake was sent to say, by the id it carried.
    Said {
        /// The id the wake carried.
        id: String,
        /// The member whose own endpoint it woke, by their account's id.
        owner: Option<String>,
    },
}

/// What was asked, its keys and its address withheld.
impl std::fmt::Debug for Asked {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Register { name, .. } => out
                .debug_struct("Register")
                .field("name", name)
                .finish_non_exhaustive(),
            Self::List { owner } => out.debug_struct("List").field("owner", owner).finish(),
            Self::Remove { name, owner } => out
                .debug_struct("Remove")
                .field("name", name)
                .field("owner", owner)
                .finish(),
            Self::Woken { name, owner, .. } => out
                .debug_struct("Woken")
                .field("name", name)
                .field("owner", owner)
                .finish_non_exhaustive(),
            Self::Key { owner } => out.debug_struct("Key").field("owner", owner).finish(),
            Self::Said { owner, .. } => out
                .debug_struct("Said")
                .field("owner", owner)
                .finish_non_exhaustive(),
        }
    }
}

/// Where this machine keeps its push endpoints, or nothing where it keeps no configuration.
fn at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::beside_env(ctx, FILE)
}

/// Carry out what was asked of the push endpoints.
///
/// # Errors
///
/// The [`Problem`] whichever of the three refuses with.
pub fn asked(ctx: &Ctx, asked: Asked) -> Result<Outcome, Box<Problem>> {
    match asked {
        Asked::Register {
            name,
            endpoint,
            p256dh,
            auth,
            owner,
        } => register(
            ctx,
            &Record {
                name,
                endpoint,
                p256dh,
                auth,
                registered: ctx.stamp(),
                owing: Vec::new(),
                owner,
                wakes: Vec::new(),
                last: None,
                failures: Vec::new(),
                proven: None,
                said: Vec::new(),
            },
        )
        .map(Outcome::PushEndpoint),
        Asked::List { owner } => listing(ctx, None, owner.as_deref()).map(Outcome::PushEndpoints),
        Asked::Remove { name, owner } => {
            remove(ctx, &name, owner.as_deref()).map(Outcome::PushEndpoints)
        }
        Asked::Woken { name, id, owner } => {
            super::woken::confirmed(ctx, &name, &id, owner.as_deref()).map(Outcome::PushEndpoints)
        }
        Asked::Key { owner } => key(ctx, owner.is_some()).map(Outcome::PushKey),
        Asked::Said { id, owner } => {
            super::woken::read(ctx, &id, owner.as_deref()).map(Outcome::Wake)
        }
    }
}

/// Register an endpoint, once its name, its address and its keys can be used.
fn register(ctx: &Ctx, record: &Record) -> Result<Registered, Box<Problem>> {
    if !names_a_key(&record.name) {
        return Err(Box::new(bad_name(&record.name)));
    }
    if super::named_host(&record.endpoint).is_none() {
        return Err(Box::new(not_https(&record.name)));
    }
    let to =
        request::subscribed(&record.endpoint, &record.p256dh, &record.auth).map_err(|why| {
            Box::new(if why.reason() == Unwritten::Endpoint {
                not_https(&record.name)
            } else {
                unreadable_keys(&record.name)
            })
        })?;
    if !request::sealable(ctx, &to) {
        return Err(Box::new(unreadable_keys(&record.name)));
    }
    let browsers = super::is_a_browsers(&record.endpoint);
    if browsers && !crate::settings::browser_push(ctx) {
        return Err(Box::new(browsers_asleep()));
    }
    let path = at(ctx).ok_or_else(nowhere)?;
    let answer = Registered {
        name: record.name.clone(),
        host: super::host_of(&record.endpoint),
        fingerprint: super::fingerprint_of(&record.endpoint),
        registered: record.registered,
        note: browsers.then(|| crate::settings::own::BROWSER_PUSH_NOTE.to_owned()),
        rehearsed: ctx.dry_run,
    };
    let mut refused = None;
    let kept = if ctx.dry_run {
        read(&path).map(|kept| refused = taken(&kept, &record.name))
    } else {
        crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
            refused = taken(kept, &record.name).or_else(|| {
                journalled(
                    ctx,
                    &record.name,
                    Kind::PushEndpointRegistered {
                        name: record.name.clone(),
                    },
                )
                .err()
            });
            if refused.is_none() {
                kept.endpoints.push(record.clone());
            }
            Ok(())
        })
    };
    kept.map_err(|failure| Box::new(failure.problem()))?;
    refused.map_or(Ok(answer), Err)
}

/// The public half of the key every wake is signed with, made first where there is none:
/// for the operator, and for a member while browsers are woken.
fn key(ctx: &Ctx, member: bool) -> Result<PushKey, Box<Problem>> {
    if member && !crate::settings::browser_push(ctx) {
        return Err(Box::new(browsers_asleep()));
    }
    super::vapid::pair(ctx)
        .map(|pair| PushKey {
            public_key: pair.application_server_key().to_owned(),
        })
        .map_err(|failure| Box::new(failure.problem()))
}

/// Remove the endpoint holding `name`, where it is `owner`'s own or nobody is named.
fn remove(ctx: &Ctx, name: &str, owner: Option<&str>) -> Result<Listing, Box<Problem>> {
    let path = at(ctx).ok_or_else(nowhere)?;
    let mut refused = None;
    let held = |kept: &Kept| {
        kept.endpoints
            .iter()
            .any(|one| one.name == name && owned_by(one, owner))
    };
    if ctx.dry_run {
        let kept = read(&path).map_err(|failure| Box::new(failure.problem()))?;
        if !held(&kept) {
            return Err(Box::new(not_registered(name)));
        }
    } else {
        crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
            refused = if held(kept) {
                forgotten(ctx, kept, name).err()
            } else {
                Some(Box::new(not_registered(name)))
            };
            Ok(())
        })
        .map_err(|failure| Box::new(failure.problem()))?;
    }
    refused.map_or_else(|| listing(ctx, Some(name.to_owned()), owner), Err)
}

/// Whether `record` is `owner`'s own, where a member is named.
fn owned_by(record: &Record, owner: Option<&str>) -> bool {
    owner.is_none_or(|owner| record.owner.as_deref() == Some(owner))
}

/// Take `name` out of `kept`, once the journal says so, and forget what was sent with the
/// last of them, so a phone registered later is not sent what was said meanwhile.
fn forgotten(ctx: &Ctx, kept: &mut Kept, name: &str) -> Result<(), Box<Problem>> {
    journalled(
        ctx,
        name,
        Kind::PushEndpointRemoved {
            name: name.to_owned(),
        },
    )?;
    kept.endpoints.retain(|one| one.name != name);
    if kept.endpoints.is_empty() {
        kept.told = None;
    }
    Ok(())
}

/// Every endpoint, or `owner`'s own where a member is named, and the one this request
/// removed.
fn listing(
    ctx: &Ctx,
    removed: Option<String>,
    owner: Option<&str>,
) -> Result<Listing, Box<Problem>> {
    let path = at(ctx).ok_or_else(nowhere)?;
    let kept = read(&path).map_err(|failure| Box::new(failure.problem()))?;
    Ok(Listing {
        endpoints: kept
            .endpoints
            .iter()
            .filter(|one| owned_by(one, owner))
            .map(Listed::from)
            .collect(),
        removed,
        rehearsed: ctx.dry_run,
    })
}

/// Where the record of the endpoints waiting to be woken is, where any are: nowhere where
/// waking is switched off, or where the record cannot be read.
pub(super) fn waiting_at(ctx: &Ctx) -> Option<PathBuf> {
    at(ctx)
        .filter(|_| ctx.settings.reaching.allows(REACH_WAKING_KEY))
        .filter(|path| read(path).is_ok_and(|kept| !kept.endpoints.is_empty()))
}

/// Whether any endpoint is waiting to be woken, so the stack is worth reading with nobody
/// listening.
#[must_use]
pub(crate) fn any_waiting(ctx: &Ctx) -> bool {
    waiting_at(ctx).is_some()
}

/// What names an alert and which way it went, where anything does.
pub(crate) fn said_as(alert: &Alert) -> Option<String> {
    Some(format!("{} {}", alert.id.as_ref()?, alert.moment.said()))
}

/// The record at `path`.
fn read(path: &Path) -> Result<Kept, Failure> {
    crate::settings::kept::read(path)
}

/// Where the endpoints are kept.
///
/// # Errors
///
/// A [`Problem`] where there is nowhere to keep them.
pub(super) fn kept_at(ctx: &Ctx) -> Result<PathBuf, Box<Problem>> {
    at(ctx).ok_or_else(nowhere)
}

/// The record at `path`, as a refusal where it cannot be read.
///
/// # Errors
///
/// A [`Problem`] where the record cannot be read.
pub(super) fn read_kept(path: &Path) -> Result<Kept, Box<Problem>> {
    read(path).map_err(|failure| Box::new(failure.problem()))
}

/// Every endpoint `owner` registered, or every one where nobody is named.
///
/// # Errors
///
/// A [`Problem`] where the record cannot be read.
pub(crate) fn listed_for(ctx: &Ctx, owner: Option<&str>) -> Result<Listing, Box<Problem>> {
    listing(ctx, None, owner)
}

/// The refusal of a registration under a name `kept` holds, where it holds it.
fn taken(kept: &Kept, name: &str) -> Option<Box<Problem>> {
    kept.endpoints
        .iter()
        .any(|one| one.name == name)
        .then(|| Box::new(name_taken(name)))
}

/// Write a change to the journal, by the endpoint's name alone.
fn journalled(ctx: &Ctx, name: &str, kind: Kind) -> Result<(), Box<Problem>> {
    let paths = crate::app::targets::layout(ctx).ok_or_else(nowhere)?;
    let change = Change {
        at: ctx.stamp(),
        operation: OPERATION.to_owned(),
        target: name.to_owned(),
        kind,
    };
    crate::app::recover::journalled(&paths.journal(), &[change])
        .map_err(|failure| Box::new(failure.problem()))
}

/// There is nowhere to keep an endpoint.
fn nowhere() -> Box<Problem> {
    Box::new(Failure::Nowhere.problem())
}

/// The word cannot name an endpoint.
fn bad_name(name: &str) -> Problem {
    Problem::new(
        NOT_A_PUSH_NAME,
        format!("{name} cannot name a push endpoint"),
        "A name is lower-case letters, digits, dots, dashes and underscores.",
        Remedy::new("Name it after the phone it wakes, as in pixel-8"),
    )
    .in_state(State::Guided)
}

/// Another endpoint holds the name.
fn name_taken(name: &str) -> Problem {
    Problem::new(
        PUSH_NAME_TAKEN,
        format!("A push endpoint named {name} is already registered"),
        "Nothing was registered.",
        Remedy::new("Remove that one, or register this one under another name"),
    )
    .in_state(State::Guided)
}

/// The address is not `https` at a plain host name.
fn not_https(name: &str) -> Problem {
    Problem::new(
        PUSH_NOT_HTTPS,
        format!(
            "The address given for the push endpoint {name} is not an https address at a \
             host's name"
        ),
        "A push endpoint is reached over https at a host name of plain letters, digits and \
         hyphens, never an IP address, an internationalised name or one ending in a dot, and its \
         address carries no login and is at most 2048 bytes, so nothing was registered.",
        Remedy::new("Register the https address the phone's distributor gives"),
    )
    .in_state(State::Guided)
}

/// The keys cannot be encrypted to.
fn unreadable_keys(name: &str) -> Problem {
    Problem::new(
        PUSH_KEYS_UNREADABLE,
        format!("The WebPush keys given for the push endpoint {name} cannot be encrypted to"),
        "They are a P-256 public key and a 16-byte secret, each in base64url, so nothing was \
         registered.",
        Remedy::new("Make a new WebPush key pair on the phone, and register that"),
    )
    .in_state(State::Guided)
}

/// A browser's push service, asked of while browsers are not woken.
fn browsers_asleep() -> Problem {
    Problem::new(
        BROWSER_PUSH_OFF,
        "Browsers are not woken on this stack",
        "A wake sent to a browser goes through its vendor's push service, which leaves the \
         self-hosted posture through that vendor, and LEMONFIBER_BROWSER_PUSH is off, so \
         nothing was registered or answered.",
        Remedy::new(
            "Switch LEMONFIBER_BROWSER_PUSH on to accept that, or wake a phone through a \
             UnifiedPush distributor the household runs",
        ),
    )
    .in_state(State::Guided)
}

/// No endpoint holds the name.
fn not_registered(name: &str) -> Problem {
    Problem::new(
        PUSH_NOT_REGISTERED,
        format!("No push endpoint is named {name}"),
        "Nothing was removed.",
        Remedy::new("List the push endpoints, and name one of them"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
