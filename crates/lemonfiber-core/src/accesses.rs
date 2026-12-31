//! How each account of the household is got in to: when its password was chosen or reset, and
//! what the doctor's last try without one came to.
//!
//! Kept by the media server's id for the account, because a name moves and an id does not.
//! **A record that cannot be read is never taken for an empty one**: an empty one says that
//! nobody was reset and nobody chose a password.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::app::{record, Ctx};
use crate::config::paths::ACCESSES as RECORD;
use crate::error::Problem;
use crate::instant::Instant;
use crate::ports::service::{ClaimedAt, Member, PasswordsChanged};

pub(crate) mod judging;
pub(crate) mod trying;

/// Every account something is recorded of.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accesses {
    /// When the decline service was last asked who chose a password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claims_read: Option<Instant>,
    /// What is recorded of each account, by the media server's id for it.
    pub accounts: BTreeMap<String, Access>,
}

/// What is recorded of how one account is got in to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    /// The account's name when this was last written.
    pub name: String,
    /// The last password its person chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Chosen>,
    /// When somebody last signed in with its one-time code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_used: Option<Instant>,
    /// When it was last given a password in place of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<Instant>,
    /// The doctor's last try to sign in without a password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<Tried>,
    /// Since when it is owed the right to administer the media server, which a reset took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owed: Option<Instant>,
    /// When every session its person had open at lemonfiber was last ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Instant>,
}

/// When an account was last given a password, by lemonfiber and by its person, as far as is on
/// record: every reset and every password chosen moves it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Last {
    /// The last reset.
    reset: Option<Instant>,
    /// The last password its person chose, or began to.
    chosen: Option<Chosen>,
    /// The last sign-in with its one-time code.
    code_used: Option<Instant>,
}

impl Last {
    /// Each of its moments, as an offer names them.
    pub(crate) fn words(self) -> [String; 4] {
        let at = |one: Option<Instant>| one.map_or_else(String::new, |at| at.seconds().to_string());
        [
            at(self.reset),
            at(self.chosen.map(|chosen| chosen.at)),
            self.chosen
                .map_or_else(String::new, |chosen| chosen.finished.to_string()),
            at(self.code_used),
        ]
    }
}

impl Access {
    /// When it was last given a password.
    pub(crate) const fn last(&self) -> Last {
        Last {
            reset: self.reset,
            chosen: self.chosen,
            code_used: self.code_used,
        }
    }
}

/// A password somebody chose, or began to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chosen {
    /// When.
    pub at: Instant,
    /// By which way.
    pub by: Way,
    /// Whether it is finished: whether one that is not took the password is not known.
    pub finished: bool,
    /// Whether a device signed in before it was chosen may still be.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_alone: bool,
}

/// By which way somebody chose a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    /// On the page their personal link opened.
    Page,
    /// In the app.
    App,
    /// At the media server.
    MediaServer,
}

impl From<ClaimedAt> for Way {
    fn from(at: ClaimedAt) -> Self {
        match at {
            ClaimedAt::Page => Self::Page,
            ClaimedAt::Contract => Self::App,
        }
    }
}

/// One try of the doctor's to sign in to an account without a password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tried {
    /// When.
    pub at: Instant,
    /// What it came to.
    pub answered: Answered,
    /// Why it told nothing, where it did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
    /// The last sign-in the media server named before the try, which leaves one of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in_before: Option<Instant>,
    /// The last activity the media server named before the try.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_before: Option<Instant>,
    /// When the media server says the account was last used, read right after the try: a later
    /// moment is somebody's use of it. Absent where the try was cut off before that reading, so
    /// who used the account last is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<Instant>,
}

/// What a try to sign in without a password came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answered {
    /// The account opened.
    Opens,
    /// The account asked for a password.
    Asks,
    /// It was not tried, so it is not known.
    Untried,
}

/// The record as it stands.
#[derive(Debug)]
pub enum OnRecord {
    /// There is none, so nothing was ever recorded.
    Missing,
    /// There is one that cannot be read, so what it holds is not known.
    Unreadable(Box<Problem>),
    /// What it holds.
    Read(Accesses),
}

impl OnRecord {
    /// What is recorded of the account the media server files as `id`, where that can be read.
    #[must_use]
    pub fn of(&self, id: &str) -> Option<&Access> {
        match self {
            Self::Read(held) => held.accounts.get(id),
            Self::Missing | Self::Unreadable(_) => None,
        }
    }
}

/// The record's file, or that there is none.
#[derive(Default, Deserialize)]
#[serde(from = "Accesses")]
struct Filed(Option<Accesses>);

impl From<Accesses> for Filed {
    fn from(held: Accesses) -> Self {
        Self(Some(held))
    }
}

/// The record as it stands, with one that is missing told apart from one that cannot be read.
#[must_use]
pub fn on_record(ctx: &Ctx) -> OnRecord {
    match record::read(crate::app::targets::beside_env(ctx, RECORD).as_deref()) {
        Ok(Filed(Some(held))) => OnRecord::Read(held),
        Ok(Filed(None)) => OnRecord::Missing,
        Err(problem) => OnRecord::Unreadable(problem),
    }
}

/// Change what is recorded of `member`, held from the reading to the writing.
///
/// The one way anything is written of an account here. Whoever gives an account a new password
/// writes that first, and goes on only where this succeeded.
///
/// # Errors
///
/// Where there is nowhere to keep it, or the record cannot be read or written.
pub fn noted(
    ctx: &Ctx,
    member: &Member,
    change: &mut dyn FnMut(&mut Access),
) -> Result<(), Box<Problem>> {
    record::changed(ctx, RECORD, &mut |held: &mut Accesses| {
        let access = held.accounts.entry(member.id.clone()).or_default();
        access.name.clone_from(&member.name);
        change(access);
    })
}

/// Put this machine's record from its configuration directory `config` in place of the one a
/// backup staged at `staged` holds, before anything of the backup is put back. Where this
/// machine has none, the backup's stays.
///
/// What was chosen, reset and tried since the backup was made is only on this machine, and the
/// record is kept as it is, also where it does not read as one.
///
/// # Errors
///
/// Where this machine's is there and cannot be read, or the staged one cannot be replaced.
pub fn kept_over(config: &std::path::Path, staged: &std::path::Path) -> std::io::Result<()> {
    match std::fs::read(config.join(RECORD)) {
        Ok(ours) => lemonfiber_platform::fs::write_owner_only(&staged.join(RECORD), &ours),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Whether somebody took up what an account was offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakenUp {
    /// Somebody chose a password on it since.
    Yes(Chosen),
    /// Nobody did.
    No,
    /// It could not be told, so nothing is taken back and nobody is called open on it.
    NotKnown,
}

/// Whether somebody took up the offer made on `member` at `offered`, from what is on record and
/// from whose password the media server says was changed since, where it could be asked.
///
/// Never from [`Member::claimed`]: a media server that keeps a password on every account
/// answers that for everybody. `offered` is no earlier than the password the offer itself gave
/// the account, so any change after it is somebody's own. That nobody took it up is said only
/// where the media server's record reaches back to the offer and names no change since.
#[must_use]
pub fn taken_up(
    member: &Member,
    offered: Instant,
    held: &OnRecord,
    changed: Option<&PasswordsChanged>,
) -> TakenUp {
    let chosen = held.of(&member.id).and_then(|access| access.chosen);
    let chosen = chosen.filter(|chosen| chosen.at >= offered);
    if let Some(chosen) = chosen.filter(|chosen| chosen.finished) {
        return TakenUp::Yes(chosen);
    }
    let theirs: Vec<Option<Instant>> = changed
        .into_iter()
        .flat_map(|record| &record.changed)
        .filter(|one| one.member == member.id)
        .map(|one| one.at)
        .collect();
    let latest = theirs.iter().flatten().max().copied();
    if let Some(at) = latest.filter(|at| *at > offered) {
        let by = chosen.map_or(Way::MediaServer, |begun| begun.by);
        return TakenUp::Yes(Chosen {
            at,
            by,
            finished: true,
            not_alone: false,
        });
    }
    if let Some(begun) = chosen {
        return TakenUp::Yes(begun);
    }
    let whole = changed.is_some_and(|record| record.reaches_back) && !theirs.contains(&None);
    if whole && !matches!(held, OnRecord::Unreadable(_)) {
        TakenUp::No
    } else {
        TakenUp::NotKnown
    }
}

#[cfg(test)]
mod tests;
