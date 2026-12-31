//! Every value the secret store holds, and every one this run handed to an adapter, taken out of
//! what an adapter says.

use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use lemonfiber_contract::carrying::presents_nothing;
use lemonfiber_contract::{Handed, Withholding};

use crate::app::engine::first::withheld;
use crate::app::Ctx;
use crate::config::paths::{PLUGINS, SETTINGS};
use crate::error::withheld::{login, path_keys};
use crate::settings::stamped::{stamp, Stamp};

/// How long ago a file was written at least for a reading of it to be kept: one written again
/// sooner may bear the same time.
const SETTLED: Duration = Duration::from_secs(2);

/// How many secrets that crossed to or from an adapter are held at most. A run that lasts for weeks
/// is answered new ones all the time, a sign-in or a link each. One that crosses again is the newest
/// again, and the one that crossed longest ago is no longer withheld once so many crossed since,
/// unless the store holds it or it was read from a service's own file.
const CROSSED_AT_MOST: usize = 1024;

/// How many values that crossed and only may be a secret are held at most, the same way.
const DOUBTED_AT_MOST: usize = 256;

/// What no adapter's words may repeat, shared by every clone of a context.
#[derive(Default)]
pub struct Withheld(Mutex<Known>);

#[derive(Default)]
struct Known {
    /// Each secret read from a service's own file, held as long as the run lasts.
    learned: BTreeSet<String>,
    /// Each secret that crossed to or from an adapter, the oldest first: [`CROSSED_AT_MOST`] of them.
    crossed: VecDeque<String>,
    /// Each other value that crossed and may be one, the oldest first: [`DOUBTED_AT_MOST`] of them.
    doubted: VecDeque<String>,
    /// How often a secret was met that was not held.
    met: u64,
    /// The store as it was last read.
    read: Option<Read>,
}

/// One reading of the store, which stands while its files do.
struct Read {
    of: Files,
    held: Vec<String>,
}

/// The files the store is read from, and when each was last written.
#[derive(PartialEq, Eq)]
struct Files {
    env: Option<PathBuf>,
    is_rehearsal: bool,
    stamps: Vec<Stamp>,
}

impl Files {
    fn of(ctx: &Ctx) -> Self {
        let env = ctx.settings.env_file.clone();
        let beside = |name: &str| env.as_deref().map(|env| env.with_file_name(name));
        let read = [
            env.clone(),
            crate::settings::secrets_at(ctx),
            beside(SETTINGS),
            beside(PLUGINS),
        ];
        Self {
            stamps: read.iter().flatten().map(|at| stamp(at)).collect(),
            is_rehearsal: ctx.dry_run,
            env,
        }
    }

    /// Whether each was written so long ago that writing it again shows.
    fn are_settled(&self) -> bool {
        let now = SystemTime::now();
        self.stamps.iter().flatten().all(|(written, _)| {
            now.duration_since(*written)
                .is_ok_and(|since| since > SETTLED)
        })
    }
}

impl Known {
    /// Hold `value`, where it is long enough to stand for nothing else.
    fn hold(&mut self, value: Handed<'_>) {
        match value {
            Handed::Secret(secret) => {
                let secrets = telling(whole_and_parts(secret));
                let is_new = secrets.iter().any(|one| !self.crossed.contains(one));
                self.met += u64::from(is_new);
                renew(&mut self.crossed, secrets, CROSSED_AT_MOST);
            }
            Handed::Doubted(text) if is_an_address(text) => {
                renew(
                    &mut self.doubted,
                    telling(secrets_in(text)),
                    DOUBTED_AT_MOST,
                );
            }
            Handed::Doubted(text) => {
                renew(
                    &mut self.doubted,
                    telling(whole_and_parts(text)),
                    DOUBTED_AT_MOST,
                );
            }
        }
    }

    /// Each secret read from a service's own file, and the latest that crossed.
    fn certain(&self) -> impl Iterator<Item = &String> {
        self.learned.iter().chain(&self.crossed)
    }
}

/// Hold each of `values` among `held` as the newest, the oldest left out past `at_most`.
fn renew(held: &mut VecDeque<String>, values: Vec<String>, at_most: usize) {
    for value in values {
        held.retain(|one| *one != value);
        held.push_back(value);
    }
    held.drain(..held.len().saturating_sub(at_most));
}

/// `text`, and what within it may be a secret.
fn whole_and_parts(text: &str) -> Vec<String> {
    std::iter::once(text.to_owned())
        .chain(secrets_in(text))
        .collect()
}

/// Each of `values` as long as a value of the store is withheld from, but for the name of an
/// account lemonfiber sets up.
fn telling(values: Vec<String>) -> Vec<String> {
    let mut telling = withheld::longest_first(values);
    telling.retain(|one| !crate::credential::names_an_account(one));
    telling
}

/// Each scheme an address lemonfiber hands an adapter begins with.
const SCHEMES: &[&str] = &["http", "https", "socks5", "tls", "ws", "wss"];

/// Whether `text` is an address, and no other text with `://` in it.
fn is_an_address(text: &str) -> bool {
    text.split_once("://")
        .is_some_and(|(scheme, _)| SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()))
}

impl Withheld {
    /// `secret` was read from a service's own file: nothing said from now on may repeat it.
    pub(crate) fn learned(&self, secret: &str) {
        let secrets = telling(whole_and_parts(secret));
        let mut known = self.known();
        for one in secrets {
            known.met += u64::from(known.learned.insert(one));
        }
    }

    /// Each secret this run read from a service's own file, and the latest that crossed to or from an
    /// adapter; what only may be one is not among them.
    pub(crate) fn certain(&self) -> Vec<String> {
        self.known().certain().cloned().collect()
    }

    /// How often this run met a secret it did not hold, so that a reader knows to look again.
    pub(crate) fn met(&self) -> u64 {
        self.known().met
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Every value to withhold, the store read again where one of its files was written since;
    /// nothing where it cannot be read.
    fn held(&self, ctx: &Ctx) -> Option<Vec<String>> {
        let of = Files::of(ctx);
        let mut known = self.known();
        let standing = known.read.as_ref().filter(|read| read.of == of);
        let mut held = if let Some(read) = standing {
            read.held.clone()
        } else {
            let held = withheld::stored(ctx)?;
            known.read = of.are_settled().then(|| Read {
                of,
                held: held.clone(),
            });
            held
        };
        held.extend(known.certain().chain(&known.doubted).cloned());
        Some(withheld::longest_first(held))
    }
}

/// What the adapters asked in one context may not repeat.
pub(super) struct Stored(Ctx);

impl Stored {
    /// What `ctx` holds.
    pub(super) fn of(ctx: &Ctx) -> Self {
        Self(ctx.clone())
    }
}

impl Withholding for Stored {
    fn withhold(&self, words: Vec<&mut String>) -> bool {
        let held = self.0.withheld.held(&self.0);
        let mut is_any = false;
        for word in words {
            let said = withheld::text(held.as_deref(), word);
            is_any |= said != *word;
            *word = said;
        }
        is_any
    }

    fn handed(&self, values: Vec<Handed<'_>>) {
        let mut known = self.0.withheld.known();
        values.into_iter().for_each(|value| known.hold(value));
    }
}

/// What within `value` may be a secret where it reads as an address: its login, the values of its
/// query but those known to hold none, and the keys in its path, each as it is written and decoded.
fn secrets_in(value: &str) -> Vec<String> {
    let Some((_, address)) = value.split_once("://") else {
        return Vec::new();
    };
    let login = login(value).map_or("", |(_, login, _)| login);
    let (name, password) = login.split_once(':').unwrap_or((login, ""));
    let query = address.split_once('?').map_or("", |(_, query)| query);
    let path = address.split(['?', '#']).next().unwrap_or_default();
    [name, password]
        .into_iter()
        .chain(
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .filter(|(name, value)| !presents_nothing(name, value))
                .map(|(_, value)| value),
        )
        .chain(path_keys(path))
        .flat_map(|written| {
            let spaced = written.replace('+', " ");
            [
                Some(written.to_owned()),
                crate::pass::decoded(written),
                crate::pass::decoded(&spaced),
            ]
        })
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests;
