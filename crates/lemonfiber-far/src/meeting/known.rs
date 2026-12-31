//! What the stack's end knows of the far end: what was offered it, whether its key was
//! introduced, and what was last heard of it. The secret and the key are held as hashes.

use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lemonfiber_pin::sha256;
use lemonfiber_ports::random::Random;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::proof::number;
use crate::wire::{spoken, Hello, Runs, Told};
use crate::{hexadecimal, Saying};

/// What says the time, in seconds since the epoch.
pub type Now = Arc<dyn Fn() -> u64 + Send + Sync>;

/// The most later uses of a secret that are kept.
const TRIED: usize = 8;

/// How many seconds pass at least before what changes at every call is written again.
const AGAIN: u64 = 30;

/// How many random bytes are drawn for the number the operator compares.
const NONCE: usize = 16;

/// The longest version of a caller that is kept.
const LONGEST: usize = 32;

/// What lemonfiber offers the far end with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    /// The SHA-256 of the secret in the command.
    pub secret: String,
    /// Until when it works, in seconds since the epoch.
    pub until: u64,
    /// Whether connecting is finished, from when on no other key is taken: a number was typed for
    /// the one that is known.
    pub settled: bool,
    /// Whether the far end is still wanted.
    pub wanted: bool,
    /// The SHA-256 of the secret of a command that was taken back: the key introduced with it
    /// is known no more.
    #[serde(default)]
    pub withdrawn: Option<String>,
}

impl Offered {
    /// Whether the key of `met` was introduced with a command that was taken back.
    fn took_back(&self, met: &Met) -> bool {
        self.withdrawn.is_some() && self.withdrawn == met.used
    }
}

/// Why a call was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Its key was never introduced.
    Unknown,
    /// Its secret no longer works.
    Late,
    /// Its secret was used before.
    Used,
    /// Another program that holds its key was calling already.
    Elsewhere,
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
    /// The SHA-256 of the public half of the key introduced with it.
    pub key: Option<String>,
    /// What was drawn once that key was taken.
    pub nonce: Option<String>,
    /// The number the far end that holds it shows, for the operator to type.
    pub number: Option<String>,
    /// What was heard of the far end that holds it.
    pub heard: Option<Heard>,
    /// Every later use of that secret.
    pub tried: Vec<NotTaken>,
    /// The last call that was not taken.
    pub refused: Option<NotTaken>,
}

impl Met {
    /// Whether `typed` is the number the far end shows, however its digits stand apart.
    #[must_use]
    pub fn shows(&self, typed: &str) -> bool {
        let digits = |text: &str| -> String {
            let apart = |one: &char| !one.is_whitespace() && *one != '-';
            text.chars().filter(apart).collect()
        };
        self.number
            .as_deref()
            .is_some_and(|number| digits(number) == digits(typed))
    }

    /// Know the key no more, nor what was heard of who holds it.
    fn forget(&mut self) {
        (self.key, self.heard) = (None, None);
        (self.nonce, self.number) = (None, None);
    }
}

/// What a call comes to.
pub(crate) struct Calls {
    /// What it is told.
    pub(crate) told: Told,
    /// What was drawn once its key was taken, until connecting is finished.
    pub(crate) nonce: Option<String>,
}

/// What a key is known by, whose public half is `public`.
pub(crate) fn known_by(public: &str) -> String {
    sha256(public.as_bytes())
}

/// What is offered and what was met, each in a file of its own.
pub(crate) struct Book {
    offered: PathBuf,
    met: (PathBuf, Mutex<Met>),
    /// The SHA-256 of the certificate the stack's end presents.
    certificate: String,
    random: Arc<dyn Random>,
    now: Now,
    /// From when on what changes at every call is written again.
    next: AtomicU64,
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
    /// What is offered and what was met at `files`, in that order, for a stack's end that
    /// presents `certificate`.
    pub(crate) fn open(
        (offered, met): (PathBuf, PathBuf),
        (certificate, random): (String, Arc<dyn Random>),
        now: Now,
        saying: Saying,
    ) -> io::Result<Self> {
        let held = read(&met)?.unwrap_or_default();
        Ok(Self {
            offered,
            met: (met, Mutex::new(held)),
            certificate,
            random,
            now,
            next: AtomicU64::new(0),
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

    /// The SHA-256 of the public half of the key whose calls are carried.
    pub(crate) fn key(&self) -> Option<String> {
        self.met().key.clone()
    }

    /// Whether the far end is still wanted, as it is while what is offered cannot be read. Where
    /// its command was taken back, its key is known no more.
    pub(crate) fn wanted(&self) -> bool {
        let Some(offered) = self.offered() else {
            return true;
        };
        let mut met = self.met();
        let taken_back = offered.took_back(&met);
        if taken_back && met.key.is_some() {
            let mut after = met.clone();
            after.forget();
            self.becomes(&mut met, after);
        }
        offered.wanted && !taken_back
    }

    /// Write `met`, and whether it is written.
    fn keep(&self, met: &Met) -> bool {
        self.next.store((self.now)() + AGAIN, Ordering::SeqCst);
        let written = serde_json::to_vec(met)
            .map_err(io::Error::from)
            .and_then(|bytes| lemonfiber_platform::fs::write_owner_only(&self.met.0, &bytes));
        if let Err(why) = &written {
            (self.saying)(&format!("{} is not written: {why}", self.met.0.display()));
        }
        written.is_ok()
    }

    /// Have `met` be `after`, written at once where that says something else, and otherwise
    /// no more than now and then. Whether it is: a key that was introduced and could not be
    /// written is not.
    fn becomes(&self, met: &mut Met, after: Met) -> bool {
        let due = (self.now)() >= self.next.load(Ordering::SeqCst);
        let written = (weighed(&after) == weighed(met) && !due) || self.keep(&after);
        let introduced = (&after.key, &after.used) != (&met.key, &met.used);
        let kept = written || !introduced || after.key.is_none();
        if kept {
            *met = after;
        }
        kept
    }

    /// What the call that says `hello` from `from`, whose key is known by `key`, comes to.
    pub(crate) fn judged(&self, hello: &Hello, key: &str, from: IpAddr) -> Calls {
        let mut met = self.met();
        let mut after = met.clone();
        let offered = self.offered();
        let told = self.judging(&mut after, offered.as_ref(), hello, (key, from));
        let kept = self.becomes(&mut met, after);
        let told = if kept || told != Told::Taken {
            told
        } else {
            Told::Refused
        };
        let comparing = told == Told::Taken && offered.is_some_and(|offered| !offered.settled);
        Calls {
            told,
            nonce: met.nonce.clone().filter(|_| comparing),
        }
    }

    /// Note that a program called with `hello` from `from` while another holding the same key
    /// was calling already.
    pub(crate) fn elsewhere(&self, hello: &Hello, from: IpAddr) {
        let mut met = self.met();
        let mut after = met.clone();
        after.refused = Some(self.not_taken(hello, from, Why::Elsewhere));
        self.becomes(&mut met, after);
    }

    /// The call that says `hello` from `from`, not taken for `why`.
    fn not_taken(&self, hello: &Hello, from: IpAddr, why: Why) -> NotTaken {
        NotTaken {
            at: (self.now)(),
            from,
            program: plain(&hello.program),
            why,
        }
    }

    /// Note in `met` that the secret whose SHA-256 is `secret` was used by the far end that
    /// says `hello`, with the number it shows; whether anything could be drawn for that.
    fn introduced(&self, met: &mut Met, hello: &Hello, secret: &str) -> bool {
        let nonce = self.random.bytes(NONCE).map(|bytes| hexadecimal(&bytes));
        let made = nonce
            .as_deref()
            .map(|nonce| number(&hello.key, &self.certificate, secret, nonce));
        let drawn = made.is_some();
        if drawn {
            met.used = Some(secret.to_owned());
            (met.nonce, met.number) = (nonce, made);
        }
        drawn
    }

    /// What the call that says `hello` comes to where `offered` is, `met` changed to what is
    /// known after it.
    fn judging(
        &self,
        met: &mut Met,
        offered: Option<&Offered>,
        hello: &Hello,
        (key, from): (&str, IpAddr),
    ) -> Told {
        let now = (self.now)();
        if offered.is_some_and(|offered| offered.took_back(met)) {
            met.forget();
        }
        let known = met.key.as_deref() == Some(key);
        let Some(offered) = offered else {
            met.refused = Some(self.not_taken(hello, from, Why::Unknown));
            return Told::Refused;
        };
        if known && !offered.wanted {
            return Told::Leave;
        }
        if !spoken(hello.protocol, &hello.program) {
            met.refused = Some(self.not_taken(hello, from, Why::Outdated));
            return Told::Outdated;
        }
        let secret = hello.secret.as_deref().map(|one| sha256(one.as_bytes()));
        let introducing = secret.as_ref().is_some_and(|one| *one == offered.secret);
        let used = introducing && met.used == secret;
        let late = now > offered.until;
        let why = if known {
            if introducing && !used && !late {
                self.introduced(met, hello, &offered.secret);
            }
            None
        } else if used {
            if met.tried.len() < TRIED {
                met.tried.push(self.not_taken(hello, from, Why::Used));
            }
            if !offered.settled {
                met.forget();
            }
            Some(Why::Used)
        } else if introducing && offered.wanted && late {
            Some(Why::Late)
        } else if introducing
            && offered.wanted
            && !offered.settled
            && self.introduced(met, hello, &offered.secret)
        {
            met.key = Some(key.to_owned());
            (met.heard, met.refused) = (None, None);
            met.tried.clear();
            None
        } else {
            Some(Why::Unknown)
        };
        if let Some(why) = why {
            met.refused = Some(self.not_taken(hello, from, why));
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
        let mut after = met.clone();
        noted(&mut after, (self.now)(), answers, None);
        if after != *met {
            self.becomes(&mut met, after);
        }
    }
}

/// `met` without what changes at every call.
fn weighed(met: &Met) -> (Met, Option<bool>) {
    let answers = met.heard.as_ref().map(|heard| heard.answers);
    let mut met = met.clone();
    (met.heard, met.refused) = (None, None);
    (met, answers)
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
