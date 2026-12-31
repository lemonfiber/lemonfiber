//! Every key lemonfiber made at a media server for a service of its own, remembered by its
//! SHA-256 for as long as there is room.
//!
//! A key that was revoked is valid again once a backup from before that is restored, of the
//! media server alone or of everything, on any later day. So none is forgotten when it is
//! revoked: the stream guard is told of each one remembered, the oldest let go of only where
//! there are more than it keeps out.

use std::collections::BTreeSet;
use std::path::Path;

use lemonfiber_contract::capabilities::stream::KEPT_OUT_MOST;
use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::config::paths::MADE_KEYS as RECORD;
use crate::error::Problem;

/// One key, by its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Made {
    /// The key's SHA-256, in lower-case hexadecimal.
    pub(crate) key: String,
    /// The name it is filed under at the media server, unknown for one only the guard knew.
    #[serde(default)]
    pub(crate) app: Option<String>,
    /// The id of the media server it was made at, unknown for one only the guard knew.
    #[serde(default)]
    pub(crate) server: Option<String>,
    /// Whether that server listed it when it was last read, or it was made since.
    #[serde(default)]
    pub(crate) listed: bool,
}

/// What a media server lists under the names of the core's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listing {
    /// The server's id.
    pub(crate) server: String,
    /// Each key, as the name it is filed under and its SHA-256.
    pub(crate) keys: Vec<(&'static str, String)>,
}

/// The keys remembered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    /// Each, the oldest first.
    #[serde(default)]
    pub(crate) keys: Vec<Made>,
    /// How many of the oldest were let go of for want of room since that was last said.
    #[serde(default)]
    pub(crate) let_go: usize,
    /// Whether a restore put something back since the guard was last handed what it
    /// enforces.
    #[serde(default)]
    pub(crate) owed: bool,
}

impl Record {
    /// Take in each key the guard keeps out already, of which nothing else is known.
    pub(crate) fn kept_already(&mut self, held: &[String]) {
        let unknown: Vec<Made> = held
            .iter()
            .filter(|key| self.keys.iter().all(|one| one.key != **key))
            .map(|key| Made {
                key: key.clone(),
                app: None,
                server: None,
                listed: false,
            })
            .collect();
        self.keys.splice(0..0, unknown);
    }

    /// Take in what a media server lists: each key there, and that no other made at it is.
    pub(crate) fn read(&mut self, listing: &Listing) {
        for one in &mut self.keys {
            if one.server.as_deref() == Some(listing.server.as_str()) {
                one.listed = false;
            }
        }
        for (app, key) in &listing.keys {
            self.made(app, &listing.server, key);
        }
    }

    /// Take in `key`, made at `server` under the name `app`.
    pub(crate) fn made(&mut self, app: &str, server: &str, key: &str) {
        let made = Made {
            key: key.to_owned(),
            app: Some(app.to_owned()),
            server: Some(server.to_owned()),
            listed: true,
        };
        match self.keys.iter_mut().find(|one| one.key == made.key) {
            Some(known) => *known = made,
            None => self.keys.push(made),
        }
    }

    /// Let go of the oldest where there are more than the guard keeps out, one no server is
    /// known to list before any that one lists.
    pub(crate) fn bounded(&mut self) {
        for listed in [false, true] {
            while self.keys.len() > KEPT_OUT_MOST {
                let Some(oldest) = self.keys.iter().position(|one| one.listed == listed) else {
                    break;
                };
                self.keys.remove(oldest);
                self.let_go += 1;
            }
        }
    }

    /// Take in what `other` remembers and this does not.
    fn joined(&mut self, other: Self) {
        let known: BTreeSet<String> = self.keys.iter().map(|one| one.key.clone()).collect();
        let more = other
            .keys
            .into_iter()
            .filter(|one| !known.contains(&one.key))
            .map(|one| Made {
                listed: false,
                ..one
            });
        self.keys.extend(more);
        self.let_go += other.let_go;
        self.bounded();
    }

    /// The SHA-256 of each, sorted as an envelope names them.
    pub(crate) fn hashes(&self) -> Vec<String> {
        let mut hashes: Vec<String> = self.keys.iter().map(|one| one.key.clone()).collect();
        hashes.sort_unstable();
        hashes.dedup();
        hashes
    }

    /// Whether `server`, which could not be read, may hold a key of `app`'s still.
    pub(crate) fn may_hold(&self, server: &str, app: &str) -> bool {
        self.keys.iter().any(|one| {
            one.listed && one.server.as_deref() == Some(server) && one.app.as_deref() == Some(app)
        })
    }

    /// What is said where some were let go of.
    pub(crate) fn said_let_go(&self) -> Option<String> {
        (self.let_go > 0).then(|| {
            format!(
                "The stream guard keeps out the newest {} keys lemonfiber made at a media \
                 server, and {} older are no longer among them: a backup from before one of \
                 those was replaced brings a key back that the guard lets through",
                KEPT_OUT_MOST, self.let_go
            )
        })
    }
}

/// What is remembered.
pub(crate) fn kept(ctx: &Ctx) -> Record {
    crate::app::record::beside(ctx, RECORD)
}

/// What is remembered once `change` is made to it, written where this run writes and a
/// configuration is here to keep it beside.
///
/// # Errors
///
/// Why it cannot be read or written.
pub(crate) fn changed(ctx: &Ctx, change: impl Fn(&mut Record)) -> Result<Record, String> {
    let mut now = Record::default();
    let mut changing = |record: &mut Record| {
        change(record);
        now = record.clone();
        record.let_go = 0;
    };
    if ctx.dry_run || ctx.settings.env_file.is_none() {
        changing(&mut kept(ctx));
        return Ok(now);
    }
    crate::app::record::changed::<Record>(ctx, RECORD, &mut changing).map_err(|problem| {
        format!(
            "lemonfiber could not remember the keys it made at the media server: {}",
            problem.summary
        )
    })?;
    Ok(now)
}

/// What is remembered beneath `config`, before a restore writes over it.
pub(crate) fn before_a_restore(config: &Path) -> Record {
    crate::app::record::kept(Some(&config.join(RECORD)))
}

/// Take in that the guard was handed what it enforces since the last restore.
pub(crate) fn handed(ctx: &Ctx) {
    if kept(ctx).owed {
        let _ = changed(ctx, |record| record.owed = false);
    }
}

/// Remember beneath `config`, beside what a restore put back, each key of `before` too, and
/// that the guard is owed what it enforces. Nothing is written where no key is remembered on
/// either side and no plugin brings a stream guard, as `guarded` says: nothing is owed then.
///
/// # Errors
///
/// Why it cannot be written.
pub(crate) fn after_a_restore(
    config: &Path,
    before: Record,
    guarded: bool,
) -> Result<(), Box<Problem>> {
    let at = config.join(RECORD);
    if !guarded && before == Record::default() && !at.exists() {
        return Ok(());
    }
    let mut record: Record = crate::app::record::kept(Some(&at));
    record.joined(before);
    record.owed = true;
    crate::app::record::keep(Some(&at), &record)
}

#[cfg(test)]
mod tests;
