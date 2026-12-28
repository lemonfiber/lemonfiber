//! What a curator or the media server tells the core happened, taken only with the key the
//! core handed that one service, and told as the household chose to be told.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::alert::{Named, Outside};
use crate::app::Ctx;
use crate::config::paths::NOTIFY_EVENTS;
use crate::error::codes::notify::EVENTS_REFUSED;
use crate::error::Severity;
use crate::error::{Problem, Remedy, State};
use crate::ports::digest::sha256;

/// The digest of the key each service tells the core with, by the service's id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Keyed {
    /// Each service's key, as its SHA-256.
    #[serde(default)]
    pub keys: BTreeMap<String, String>,
}

pub use crate::ports::service::{Event, Happened};

pub(crate) use fenced::behind_a_fence;
pub(crate) use reached::{served, Served, Told};
pub use reached::{HOST, PATH};

/// Each contract whose `events` operation has a filler tell the core what happened, as its
/// capability and major.
pub(crate) const TOLD_OVER: [(&str, u32); 2] = [
    (
        lemonfiber_contract::capabilities::library::curate::CAPABILITY,
        lemonfiber_contract::capabilities::library::curate::MAJOR,
    ),
    (
        lemonfiber_contract::capabilities::media::serve::CAPABILITY,
        lemonfiber_contract::capabilities::media::serve::MAJOR,
    ),
];

/// The capability over whose contract a service speaking `speaks`, each contract at whatever
/// minor, tells the core what happened, where it does.
pub(crate) fn tells(speaks: &[String]) -> Option<&'static str> {
    TOLD_OVER
        .iter()
        .find(|(capability, major)| lemonfiber_contract::speaks(speaks, capability, *major))
        .map(|(capability, _)| *capability)
}

/// Where the keys are kept, where anywhere is configured.
fn at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::beside_env(ctx, NOTIFY_EVENTS)
}

/// Each service the core made a key to tell it what happened with.
///
/// # Errors
///
/// Where the keys cannot be read.
pub(crate) fn keyed(ctx: &Ctx) -> Result<Vec<String>, crate::config::store::Failure> {
    let keyed = at(ctx).map_or_else(|| Ok(BTreeMap::new()), |path| keyed_at(&path))?;
    Ok(keyed.into_keys().collect())
}

/// The digest of the key `service` tells the core what happened with, where it was made one.
///
/// # Errors
///
/// Where the keys cannot be read.
pub(crate) fn digest_of(
    ctx: &Ctx,
    service: &str,
) -> Result<Option<String>, crate::config::store::Failure> {
    let keyed = at(ctx).map_or_else(|| Ok(BTreeMap::new()), |path| keyed_at(&path))?;
    Ok(keyed.get(service).cloned())
}

/// A fresh key for `service` to tell the core with, its digest kept in place of any it had.
///
/// # Errors
///
/// Why none could be minted or kept.
pub(crate) fn minted(ctx: &Ctx, service: &str) -> Result<String, String> {
    let path = at(ctx).ok_or_else(|| "there is nowhere to keep it".to_owned())?;
    let key = crate::secret::generate(ctx.seams.random.as_ref())
        .ok_or_else(|| crate::secret::NO_RANDOMNESS_FOR_PASSWORD.to_owned())?;
    crate::settings::kept::changed(&path, &mut |kept: &mut Keyed| {
        kept.keys.insert(service.to_owned(), sha256(&key));
        Ok(())
    })
    .map_err(|failure| failure.to_string())?;
    Ok(key)
}

/// Forget the key of each of `services`, so what any of them tells the core from now on is
/// refused until it is minted another.
///
/// # Errors
///
/// Where the keys cannot be read or written, which leaves them standing.
pub(crate) fn forgotten(ctx: &Ctx, services: &[&str]) -> Result<(), crate::config::store::Failure> {
    let Some(path) = at(ctx) else {
        return Ok(());
    };
    crate::settings::kept::changed(&path, &mut |kept: &mut Keyed| {
        kept.keys
            .retain(|service, _| !services.contains(&service.as_str()));
        Ok(())
    })
}

/// Each service whose key the file of keys at `path` holds, with the key's digest.
///
/// # Errors
///
/// Where it cannot be read.
pub(crate) fn keyed_at(
    path: &std::path::Path,
) -> Result<BTreeMap<String, String>, crate::config::store::Failure> {
    let kept: Keyed = crate::settings::kept::read(path)?;
    Ok(kept.keys)
}

/// Have the file of keys at `path` hold none, whatever it holds.
///
/// # Errors
///
/// Where it cannot be written.
pub(crate) fn emptied(path: &std::path::Path) -> Result<(), crate::config::store::Failure> {
    crate::settings::kept::emptied::<Keyed>(path)
}

/// An event a service posted, the key it presented, and where it came from.
#[derive(Clone, PartialEq, Eq)]
pub struct Telling {
    /// The key the service presented.
    pub presented: String,
    /// What it told of.
    pub event: Event,
    /// The address it came from, where it came over a socket.
    pub from: Option<IpAddr>,
}

impl std::fmt::Debug for Telling {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Telling")
            .field("presented", &"withheld")
            .field("event", &self.event)
            .field("from", &self.from)
            .finish()
    }
}

/// Which service told of an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Heard {
    /// The service whose key it presented.
    pub service: String,
}

/// What `telling` came to, as [`intake`] takes it.
///
/// # Errors
///
/// As [`intake`].
pub(crate) async fn heard_of(ctx: &Ctx, telling: Telling) -> Result<Heard, Box<Problem>> {
    intake(ctx, &telling.presented, &telling.event, telling.from)
        .await
        .map(|service| Heard { service })
}

/// Take `event` from whichever service `presented` is the key of, counted as an answer
/// from `from` like a key presented, and owe every back-end that receives the stack's
/// alerts the alert it comes to, where the operator wants it.
///
/// # Errors
///
/// [`EVENTS_REFUSED`] where no service was handed `presented`, and the wait wrong answers
/// have earned where they have.
pub(crate) async fn intake(
    ctx: &Ctx,
    presented: &str,
    event: &Event,
    from: Option<IpAddr>,
) -> Result<String, Box<Problem>> {
    let now = ctx.seams.clock.now();
    let attempts = &ctx.admitting.attempts;
    let ticket = attempts
        .taken_at_a_key(from, now)
        .await
        .map_err(crate::app::admitting::Caller::held)?;
    let service = heard(ctx, presented, event)?;
    attempts
        .right(&ticket, crate::app::admitting::Door::Key, now)
        .await;
    Ok(service)
}

/// Whether `presented` is the key of a service that tells the core what happened, in a time
/// that says nothing of how much of it is right. Digests that cannot be read hold no key.
pub(crate) fn holds(ctx: &Ctx, presented: &str) -> bool {
    teller(ctx, presented).is_some()
}

/// The service `presented` is the key of, every one kept compared.
fn teller(ctx: &Ctx, presented: &str) -> Option<String> {
    let presented = sha256(presented);
    at(ctx)
        .and_then(|path| crate::settings::kept::read::<Keyed>(&path).ok())
        .and_then(|kept| {
            kept.keys
                .into_iter()
                .fold(None, |found, (service, digest)| {
                    if crate::ports::digest::same(&digest, &presented) {
                        Some(service)
                    } else {
                        found
                    }
                })
        })
}

/// Take `event` from whichever service `presented` is the key of.
fn heard(ctx: &Ctx, presented: &str, event: &Event) -> Result<String, Box<Problem>> {
    let service = teller(ctx, presented).ok_or_else(refused)?;
    let (kind, severity, said) = told(&service, event);
    if !ctx.dry_run && crate::app::appetite::recorded(ctx).wants(kind, severity) {
        super::fanning::owe_now(ctx, notification(event), &said, severity >= Severity::Error);
    }
    Ok(service)
}

/// The event kind `event` is wanted by, how serious it is, and what it says: never the
/// title, the reason a curator gave for one, or what a service said of itself, any of which
/// may name what a member asked for.
pub(super) fn told(service: &str, event: &Event) -> (&'static str, Severity, Outside) {
    let (kind, severity, words) = match event.event {
        Happened::Imported => (
            "import.succeeded",
            Severity::Advisory,
            "brought a title into the library",
        ),
        Happened::Added => (
            "import.succeeded",
            Severity::Advisory,
            "has a new title in its library",
        ),
        Happened::Failed => (
            "import.failed",
            Severity::Warning,
            "could not fetch or import a title",
        ),
        Happened::Health if event.cleared => (
            "service.health",
            Severity::Advisory,
            "says a problem it had is over",
        ),
        Happened::Health => (
            "service.health",
            Severity::Warning,
            "says something is wrong with it; its own page says what",
        ),
    };
    (
        kind,
        severity,
        Outside::about(&Named::keyed(service), words),
    )
}

/// The notification kind `event` is told as: a failure or a health problem as a problem,
/// an import or an addition as a completion.
const fn notification(event: &Event) -> crate::alert::Notification {
    match event.event {
        Happened::Failed | Happened::Health => crate::alert::Notification::Problem,
        Happened::Imported | Happened::Added => crate::alert::Notification::Completion,
    }
}

/// The refusal of an event no service was handed the key for.
fn refused() -> Box<Problem> {
    Box::new(
        Problem::new(
            EVENTS_REFUSED,
            "That key was handed to no service".to_owned(),
            "Nothing was told.",
            Remedy::new("Wire the stack again, so the service is handed its key"),
        )
        .in_state(State::Guided),
    )
}

mod fenced;
mod reached;

#[cfg(test)]
mod tests;
