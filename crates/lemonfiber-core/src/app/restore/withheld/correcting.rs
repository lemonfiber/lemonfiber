//! The records a restore leaves out of its copy what was taken away since.

use serde::de::DeserializeOwned;
use serde::Serialize;

use super::{Compared, Named, Unread, Was};
use crate::admission::Credential;
use crate::instant::Instant;
use crate::invitation::Offers;
use crate::notify::backends;
use crate::plugin::{Installed, Register};
use crate::push;

/// What `bytes` say, or why they say nothing.
fn told<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|why| why.to_string())
}

/// `body` as it is kept.
fn written<T: Serialize>(body: &T) -> Result<Vec<u8>, Unread> {
    serde_json::to_vec_pretty(body).map_err(|why| Unread::Then(why.to_string()))
}

/// The records `now` and `then` read, the first empty where this machine has none.
fn both<T: DeserializeOwned + Default>(now: Option<&[u8]>, then: &[u8]) -> Result<(T, T), Unread> {
    let then = told(then).map_err(Unread::Then)?;
    let now = now.map_or_else(|| Ok(T::default()), told);
    Ok((now.map_err(Unread::Now)?, then))
}

/// What something that is there on both sides or on one became: `Untold` where this machine has
/// no record, and `was` otherwise.
const fn became(now: Option<&[u8]>, was: Was) -> Was {
    match now {
        Some(_) => was,
        None => Was::Untold,
    }
}

/// The operator's password: today's, where the two differ.
pub(super) fn password(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let theirs: Credential = told(then).map_err(Unread::Then)?;
    let Some(now) = now else {
        return Ok(Compared {
            unnamed: 1,
            ..Compared::default()
        });
    };
    let ours: Credential = told(now).map_err(Unread::Now)?;
    if ours == theirs {
        return Ok(Compared::default());
    }
    Ok(Compared {
        without: Some(now.to_vec()),
        unnamed: 1,
        names: Vec::new(),
    })
}

/// The record of what is installed that `bytes` hold.
fn register(bytes: &[u8]) -> Result<Register, String> {
    let text = std::str::from_utf8(bytes).map_err(|why| why.to_string())?;
    Register::parse(text).map_err(|why| why.to_string())
}

/// What each plugin that is installed now may reach: only what the backup allows and today's
/// record does too.
pub(super) fn permissions(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let mut theirs = register(then).map_err(Unread::Then)?;
    let ours = now.map(register).transpose().map_err(Unread::Now)?;
    let mut names = Vec::new();
    for one in theirs.installed().to_vec() {
        let stands = match &ours {
            None => None,
            Some(ours) => match ours.holds(&one.plugin) {
                Some(stands) => Some(stands),
                None => continue,
            },
        };
        let is_gone = |grant: &crate::plugin::Grant| !is_held(stands, grant);
        let gone = one.granted.iter().filter(|grant| is_gone(grant));
        names.extend(gone.map(|grant| Named {
            name: called(grant, &one.plugin),
            was: became(now, Was::Removed),
        }));
        theirs.changing(&one.plugin, |held| held.granted.retain(|one| !is_gone(one)));
    }
    let without = (!names.is_empty()).then(|| theirs.to_json()).flatten();
    Ok(Compared {
        without: without.map(String::into_bytes),
        names,
        unnamed: 0,
    })
}

/// What `grant` of `plugin` is called: as it is approved, with the service it lets reach the
/// core, since one approval of that is a grant for each.
fn called(grant: &crate::plugin::Grant, plugin: &str) -> String {
    let approval = grant.approval(plugin);
    match grant.reaching() {
        Some(service) => format!("{approval} ({service})"),
        None => approval,
    }
}

/// Whether `stands`, a plugin as it is installed now, still has `grant`.
fn is_held(stands: Option<&Installed>, grant: &crate::plugin::Grant) -> bool {
    stands.is_some_and(|stands| stands.granted.iter().any(|one| one.alike(grant)))
}

/// The invitations of the backup that still stand today as they were made; of those that do not,
/// each that has not run out by itself at `at` is counted.
pub(super) fn invitations(
    now: Option<&[u8]>,
    then: &[u8],
    at: Instant,
) -> Result<Compared, Unread> {
    let (ours, mut theirs): (Offers, Offers) = both(now, then)?;
    let held = theirs.len();
    let mut unnamed = 0;
    theirs.retain(|id, offer| {
        let stands = ours.get(id) == Some(offer);
        unnamed += usize::from(!stands && offer.lapses > at);
        stands
    });
    let without = (theirs.len() < held).then(|| written(&theirs));
    Ok(Compared {
        without: without.transpose()?,
        names: Vec::new(),
        unnamed,
    })
}

/// The phones that are woken: each the backup holds that is there today, at the address it has
/// today.
pub(super) fn endpoints(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let (ours, mut theirs): (push::Kept, push::Kept) = both(now, then)?;
    let mut names = Vec::new();
    let mut standing = Vec::new();
    for one in std::mem::take(&mut theirs.endpoints) {
        let today = ours.endpoints.iter().find(|ours| ours.name == one.name);
        let was = match today {
            Some(ours) if ours.endpoint == one.endpoint => {
                standing.push(one);
                continue;
            }
            Some(ours) => {
                standing.push(ours.clone());
                Was::Changed
            }
            None => became(now, Was::Removed),
        };
        names.push(Named {
            name: one.name,
            was,
        });
    }
    theirs.endpoints = standing;
    let without = (!names.is_empty()).then(|| written(&theirs));
    Ok(Compared {
        without: without.transpose()?,
        names,
        unnamed: 0,
    })
}

/// Who receives on each notification service that is still there: whoever the backup names and
/// today's record does too.
pub(super) fn receivers(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let (ours, mut theirs): (backends::Kept, backends::Kept) = both(now, then)?;
    let mut unnamed = 0;
    for one in &mut theirs.backends {
        let today = ours.backends.iter().find(|ours| ours.id == one.id);
        if now.is_some() && today.is_none() {
            continue;
        }
        let held = one.receivers.len();
        one.receivers
            .retain(|member| today.is_some_and(|today| today.receivers.contains(member)));
        unnamed += held - one.receivers.len();
    }
    let without = (unnamed > 0).then(|| written(&theirs));
    Ok(Compared {
        without: without.transpose()?,
        names: Vec::new(),
        unnamed,
    })
}

#[cfg(test)]
mod tests;
