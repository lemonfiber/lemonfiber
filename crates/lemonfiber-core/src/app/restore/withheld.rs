//! What a backup of the whole stack holds of lemonfiber's own that was taken away or changed
//! since: read before anything is overwritten, and what was taken away left out of the copy.

use std::path::Path;

use serde::Serialize;

use crate::archive::Fault;
use crate::config::store;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;

use archived::Files;
use comparing::{certificate, credentials, exposure, secrets};
use correcting::{api_keys, endpoints, invitations, password, permissions, receivers};

mod archived;
mod comparing;
mod correcting;

pub(super) use archived::archived;

/// A kind of thing a backup would bring back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoreReturnKind")]
pub enum Kind {
    /// The password the operator signs in with.
    OperatorPassword,
    /// What plugins may reach.
    Permissions,
    /// Keys for the web API.
    ApiKeys,
    /// Invitations somebody could still take up.
    Invitations,
    /// Phones that are woken.
    PushEndpoints,
    /// Members who receive on a notification service.
    Receivers,
    /// Passwords and keys lemonfiber holds for services.
    Credentials,
    /// Settings that open something which is not open now.
    Exposure,
    /// The certificate phones were paired with.
    Certificate,
}

/// Whether something of a kind differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoreDiffers")]
pub enum Differs {
    /// It does.
    Yes,
    /// It could not be told, so nothing of it is kept out.
    Untold,
}

/// What a restore does with what differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoreOutcome")]
pub enum Outcome {
    /// It is left out: what stands today goes on.
    StaysOut,
    /// It comes back as the backup has it.
    ComesBack,
}

/// What became of one thing since the backup was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoreReturnedWas")]
pub enum Was {
    /// It was taken away.
    Removed,
    /// It was changed.
    Changed,
    /// That could not be told.
    Untold,
}

/// One thing of a kind, by name and never by value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreReturned")]
pub struct Named {
    /// What it is called.
    pub name: String,
    /// What became of it since the backup was made.
    pub was: Was,
}

/// One kind in which the backup differs from what stands today, or in which that cannot be told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreReturning")]
pub struct Returning {
    /// Which kind.
    pub kind: Kind,
    /// Whether something differs, or that this cannot be told.
    pub differs: Differs,
    /// Whether it stays out or comes back. What cannot be told comes back.
    pub outcome: Outcome,
    /// Each of them that has a name, all of them; empty where the kind has none. Of permissions
    /// and of what is exposed, only what would become allowed or open.
    pub names: Vec<Named>,
    /// How many there are, for a kind whose things have no name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// Why it cannot be told, where it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl Returning {
    /// Every word of it an operator reads before agreeing.
    pub(super) fn words(&self) -> Vec<String> {
        let mut words = vec![format!(
            "{:?} {:?} {:?} {:?}",
            self.kind, self.differs, self.outcome, self.count
        )];
        let named = self.names.iter();
        words.extend(named.map(|one| format!("{} {:?}", one.name, one.was)));
        words.extend(self.why.clone());
        words
    }
}

/// Why two records could not be compared.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Unread {
    /// The one of today cannot be read.
    Now(String),
    /// The backup's cannot.
    Then(String),
}

/// What comparing the backup's record with the one of today came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Compared {
    /// The backup's without what was taken away, where anything was.
    without: Option<Vec<u8>>,
    /// Each thing that differs and has a name.
    names: Vec<Named>,
    /// How many differ that have none.
    unnamed: usize,
}

impl Compared {
    /// Whether nothing differs.
    fn is_alike(&self) -> bool {
        self.names.is_empty() && self.unnamed == 0
    }
}

/// How the backup's record is compared with the one of today, or with none where this machine
/// has none, at a moment.
type Comparing = fn(Option<&[u8]>, &[u8], Instant) -> Result<Compared, Unread>;

/// One of lemonfiber's own files, and what is compared in it.
struct Record {
    file: &'static str,
    kind: Kind,
    outcome: Outcome,
    /// Whether how many there are is said, since they have no name.
    is_counted: bool,
    compare: Comparing,
}

/// The certificate phones were paired with, beneath the configuration directory.
const CERTIFICATE: &str = "companion/certificate.pem";

/// Everything compared, in the order it is said in.
const RECORDS: [Record; 10] = [
    Record {
        file: crate::config::paths::ADMISSION,
        kind: Kind::OperatorPassword,
        outcome: Outcome::StaysOut,
        is_counted: false,
        compare: password,
    },
    Record {
        file: crate::config::paths::PLUGINS,
        kind: Kind::Permissions,
        outcome: Outcome::StaysOut,
        is_counted: false,
        compare: permissions,
    },
    Record {
        file: crate::config::paths::KEYS,
        kind: Kind::ApiKeys,
        outcome: Outcome::StaysOut,
        is_counted: false,
        compare: api_keys,
    },
    Record {
        file: crate::invitation::RECORD,
        kind: Kind::Invitations,
        outcome: Outcome::StaysOut,
        is_counted: true,
        compare: invitations,
    },
    Record {
        file: crate::push::FILE,
        kind: Kind::PushEndpoints,
        outcome: Outcome::StaysOut,
        is_counted: false,
        compare: endpoints,
    },
    Record {
        file: crate::config::paths::NOTIFY_BACKENDS,
        kind: Kind::Receivers,
        outcome: Outcome::StaysOut,
        is_counted: true,
        compare: receivers,
    },
    Record {
        file: ".env",
        kind: Kind::Credentials,
        outcome: Outcome::ComesBack,
        is_counted: false,
        compare: credentials,
    },
    Record {
        file: crate::config::paths::SECRETS,
        kind: Kind::Credentials,
        outcome: Outcome::ComesBack,
        is_counted: false,
        compare: secrets,
    },
    Record {
        file: ".env",
        kind: Kind::Exposure,
        outcome: Outcome::ComesBack,
        is_counted: false,
        compare: exposure,
    },
    Record {
        file: CERTIFICATE,
        kind: Kind::Certificate,
        outcome: Outcome::ComesBack,
        is_counted: false,
        compare: certificate,
    },
];

/// Said where this machine has no such record of its own.
const NO_RECORD: &str = "this machine has no record of its own to compare it with";

/// `why` it cannot be told of `kind`, with what follows from going on where that is more than what it
/// was comes back.
fn following(kind: Kind, why: &str) -> String {
    if kind != Kind::ApiKeys {
        return why.to_owned();
    }
    format!(
        "{why}, so each of these keys opens what it opened when the backup was made if you go on, \
         also one you revoked since. Revoke it afterwards with lemonfiber key revoke <name>"
    )
}

/// Each kind in which `then`, the backup's own files, differs from what the configuration
/// directory `config` holds at `now`, or in which that cannot be told.
pub(super) fn returning(config: &Path, then: &Files, now: Instant) -> Vec<Returning> {
    let mut rows: Vec<Returning> = Vec::new();
    for record in &RECORDS {
        let Some(row) = then
            .get(record.file)
            .and_then(|then| record.judged(config, then, now))
        else {
            continue;
        };
        match rows.iter_mut().find(|one| one.kind == row.kind) {
            Some(one) => one.joined(row),
            None => rows.push(row),
        }
    }
    rows
}

/// Leave out of the copy `staged` of the configuration directory what `config` says was taken
/// away since, at `now`: what cannot be told stays in it.
///
/// # Errors
///
/// Returns the refusal where one of its files could not be read or written.
pub(super) fn kept_out(config: &Path, staged: &Path, now: Instant) -> Result<(), Box<Problem>> {
    for record in RECORDS
        .iter()
        .filter(|record| record.outcome == Outcome::StaysOut)
    {
        let at = staged.join(record.file);
        let then = held(&at).map_err(|why| unread(&at, &why))?;
        let (Some(then), Ok(Some(ours))) = (then, held(&config.join(record.file))) else {
            continue;
        };
        let compared = (record.compare)(Some(&ours), &then, now);
        if let Some(without) = compared.ok().and_then(|compared| compared.without) {
            store::write_bytes(&at, &without).map_err(|failure| Box::new(failure.problem()))?;
        }
    }
    Ok(())
}

/// The refusal of a restore whose copy of `at` cannot be read back.
fn unread(at: &Path, why: &std::io::Error) -> Box<Problem> {
    let why = Fault::new(format!("{}: {why}", at.display())).while_writing();
    super::refused::unread(&why)
}

/// What the file at `path` holds, or nothing where there is none.
fn held(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why),
    }
}

impl Record {
    /// What is said of this record as the backup has it in `then`: nothing where it is alike.
    fn judged(&self, config: &Path, then: &[u8], now: Instant) -> Option<Returning> {
        let ours = match held(&config.join(self.file)) {
            Ok(Some(ours)) => (self.compare)(Some(&ours), then, now),
            Ok(None) => Err(Unread::Now(NO_RECORD.to_owned())),
            Err(why) => Err(Unread::Now(why.to_string())),
        };
        match ours {
            Ok(compared) => self.said(compared, None),
            Err(Unread::Now(why)) => match (self.compare)(None, then, now) {
                Ok(held) if held.is_alike() => None,
                held => {
                    let why = following(self.kind, &why);
                    self.said(held.unwrap_or_default(), Some(why))
                }
            },
            Err(Unread::Then(why)) => {
                let why = format!("the backup's own record of it cannot be read: {why}");
                self.said(Compared::default(), Some(why))
            }
        }
    }

    /// The row `compared` comes to, `why` being why it could not be told.
    fn said(&self, compared: Compared, why: Option<String>) -> Option<Returning> {
        if why.is_none() && compared.is_alike() {
            return None;
        }
        let (differs, outcome) = match why {
            None => (Differs::Yes, self.outcome),
            Some(_) => (Differs::Untold, Outcome::ComesBack),
        };
        Some(Returning {
            kind: self.kind,
            differs,
            outcome,
            names: compared.names,
            count: self.is_counted.then_some(compared.unnamed),
            why,
        })
    }
}

impl Returning {
    /// This row with what `other`, of the same kind, names as well.
    fn joined(&mut self, other: Self) {
        for one in other.names {
            if !self.names.contains(&one) {
                self.names.push(one);
            }
        }
        if self.why.is_none() {
            self.why = other.why;
        }
        if other.differs == Differs::Untold {
            self.differs = Differs::Untold;
        }
    }
}

#[cfg(test)]
mod tests;
