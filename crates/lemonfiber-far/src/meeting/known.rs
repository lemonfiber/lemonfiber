//! What the stack's end knows of the far end: what was offered it, whether its key was
//! introduced, and what was last heard of it. The secret and the key are held as hashes.

use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lemonfiber_pinned::sha256;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::wire::{spoken, Hello, Runs, Told};
use crate::Saying;

/// What says the time, in seconds since the epoch.
pub type Now = Arc<dyn Fn() -> u64 + Send + Sync>;

/// The most later uses of a secret that are kept.
const TRIED: usize = 8;

/// How many seconds pass at least before it is written again that nothing changed.
const AGAIN: u64 = 30;

/// The longest version of a caller that is kept.
const LONGEST: usize = 32;

/// What lemonfiber offers the far end with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    /// The SHA-256 of the secret in the command.
    pub secret: String,
    /// Until when it works, in seconds since the epoch.
    pub until: u64,
    /// Whether connecting is finished.
    pub settled: bool,
    /// Whether the far end is still wanted.
    pub wanted: bool,
}

/// Why a call was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Its key was never introduced.
    Unknown,
    /// Its secret no longer works.
    Late,
    /// Its secret was used before.
    Used,
    /// Its version is not one the stack speaks with.
    Outdated,
}

/// A call that was not taken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotTaken {
    /// When, in seconds since the epoch.
    pub at: u64,
    /// The address it came from.
    pub from: IpAddr,
    /// The version that called.
    pub program: String,
    /// Why.
    pub why: Why,
}

/// What was heard of the far end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
    /// Its version.
    pub program: String,
    /// When it runs.
    pub runs: Runs,
    /// When it was last heard, in seconds since the epoch.
    pub at: u64,
    /// Whether its server takes connections.
    pub answers: bool,
    /// Since when that is so.
    pub since: u64,
}

/// What the stack's end met.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Met {
    /// The SHA-256 of the last secret that was used.
    pub used: Option<String>,
    /// The SHA-256 of the key introduced with it.
    pub key: Option<String>,
    /// What was heard of the far end that holds it.
    pub heard: Option<Heard>,
    /// Every later use of that secret.
    pub tried: Vec<NotTaken>,
    /// The last call that was not taken.
    pub refused: Option<NotTaken>,
}

/// What a call comes to.
pub(crate) struct Calls {
    /// What it is told.
    pub(crate) told: Told,
    /// The SHA-256 of its key.
    pub(crate) key: String,
}

/// What is offered and what was met, each in a file of its own.
pub(crate) struct Book {
    offered: PathBuf,
    met: (PathBuf, Mutex<Met>),
    now: Now,
    saying: Saying,
}

/// What the file at `at` holds, and nothing where there is none.
///
/// # Errors
///
/// Where it is there and cannot be read.
fn read<T: DeserializeOwned>(at: &Path) -> io::Result<Option<T>> {
    match std::fs::read(at) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why),
    }
}

impl Book {
    /// What is offered at `offered`, and what was met at `met`.
    pub(crate) fn open(
        offered: PathBuf,
        met: PathBuf,
        now: Now,
        saying: Saying,
    ) -> io::Result<Self> {
        let held = read(&met)?.unwrap_or_default();
        Ok(Self {
            offered,
            met: (met, Mutex::new(held)),
            now,
            saying,
        })
    }

    fn met(&self) -> MutexGuard<'_, Met> {
        self.met.1.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is offered now; nothing where it cannot be read.
    fn offered(&self) -> Option<Offered> {
        read(&self.offered).ok().flatten()
    }

    /// The SHA-256 of the key whose calls are carried.
    pub(crate) fn key(&self) -> Option<String> {
        self.met().key.clone()
    }

    /// Whether the far end is still wanted, as it is while what is offered cannot be read.
    pub(crate) fn wanted(&self) -> bool {
        self.offered().is_none_or(|offered| offered.wanted)
    }

    /// Keep `met`, and whether it is kept.
    fn keep(&self, met: &Met) -> bool {
        let written = serde_json::to_vec(met)
            .map_err(io::Error::from)
            .and_then(|bytes| lemonfiber_platform::fs::write_owner_only(&self.met.0, &bytes));
        if let Err(why) = &written {
            (self.saying)(&format!("{} is not written: {why}", self.met.0.display()));
        }
        written.is_ok()
    }

    /// What the call that says `hello` from `from` comes to.
    pub(crate) fn judged(&self, hello: &Hello, from: IpAddr) -> Calls {
        let key = sha256(hello.key.as_bytes());
        let mut met = self.met();
        let mut after = met.clone();
        let mut told = self.judging(&mut after, hello, (&key, from));
        if after != *met {
            if self.keep(&after) || after.key.is_none() {
                *met = after;
            } else if told == Told::Taken {
                told = Told::Refused;
            }
        }
        Calls { told, key }
    }

    /// The same, `met` changed to what is known after it.
    fn judging(&self, met: &mut Met, hello: &Hello, (key, from): (&str, IpAddr)) -> Told {
        let now = (self.now)();
        let not_taken = |why| NotTaken {
            at: now,
            from,
            program: plain(&hello.program),
            why,
        };
        let known = met.key.as_deref() == Some(key);
        let Some(offered) = self.offered() else {
            met.refused = Some(not_taken(Why::Unknown));
            return Told::Refused;
        };
        if known && !offered.wanted {
            return Told::Leave;
        }
        if !spoken(hello.protocol, &hello.program) {
            met.refused = Some(not_taken(Why::Outdated));
            return Told::Outdated;
        }
        let secret = hello.secret.as_deref().map(|one| sha256(one.as_bytes()));
        let introducing = secret.as_ref().is_some_and(|one| *one == offered.secret);
        let used = introducing && met.used == secret;
        let late = now > offered.until;
        let why = if known {
            if introducing && !late {
                met.used = secret;
            }
            None
        } else if used {
            if met.tried.len() < TRIED {
                met.tried.push(not_taken(Why::Used));
            }
            if !offered.settled {
                (met.key, met.heard) = (None, None);
            }
            Some(Why::Used)
        } else if !introducing || !offered.wanted {
            Some(Why::Unknown)
        } else if late {
            Some(Why::Late)
        } else {
            met.used = secret;
            met.key = Some(key.to_owned());
            (met.heard, met.refused) = (None, None);
            met.tried.clear();
            None
        };
        if let Some(why) = why {
            met.refused = Some(not_taken(why));
            return Told::Refused;
        }
        noted(
            met,
            now,
            hello.answers,
            Some((plain(&hello.program), hello.runs)),
        );
        Told::Taken
    }

    /// Note that the far end was heard, and whether its server answers.
    pub(crate) fn heard(&self, answers: bool) {
        let mut met = self.met();
        let before = met.heard.clone();
        noted(&mut met, (self.now)(), answers, None);
        let told = |heard: &Option<Heard>| heard.as_ref().map(|heard| (heard.at, heard.answers));
        let (was, is) = (told(&before), told(&met.heard));
        let anew = match (was, is) {
            (Some((at, before)), Some((now, answers))) => {
                before != answers || now.saturating_sub(at) >= AGAIN
            }
            _ => was != is,
        };
        if anew {
            self.keep(&met);
        } else {
            met.heard = before;
        }
    }
}

/// Note in `met` that the far end was heard at `now` and whether its server `answers`, as
/// `who`, where it said so again.
fn noted(met: &mut Met, now: u64, answers: bool, who: Option<(String, Runs)>) {
    let before = met.heard.take();
    let since = before
        .as_ref()
        .filter(|before| before.answers == answers)
        .map_or(now, |before| before.since);
    let who = who.or_else(|| before.map(|before| (before.program, before.runs)));
    met.heard = who.map(|(program, runs)| Heard {
        program,
        runs,
        at: now,
        answers,
        since,
    });
}

/// `program` as it may be shown: a version's own characters alone, and not many.
fn plain(program: &str) -> String {
    program
        .chars()
        .filter(|one| one.is_ascii_alphanumeric() || ".-+".contains(*one))
        .take(LONGEST)
        .collect()
}

#[cfg(test)]
mod tests;
