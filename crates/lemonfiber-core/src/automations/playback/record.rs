//! The walled store of viewing history: one file a day under lemonfiber's data directory,
//! each holding the plays that started on it and that day's totals, and beside them what
//! the recorder keeps of itself, the last proof, the backfill asked for and whose history
//! is hidden.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lemonfiber_manifest::Date;
use serde::{Deserialize, Serialize};

use super::super::Proved;
use crate::app::Ctx;
use crate::config::held::Hold;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::model::PlaybackReporting;
use crate::ports::service::{PlayedItem, Streaming};

/// The directory each day's file is in, under the playback directory.
const DAYS: &str = "days";

/// What a day's file is named after its day.
const DAY_FILE: &str = "json";

/// What the recorder keeps of itself.
pub(super) const RECORDER: &str = "recorder.json";

/// The last proof.
const PROVED: &str = "proved.json";

/// Each member who hid their history, by the account the media server files them under.
const HIDDEN: &str = "hidden.json";

/// A backfill asked for and not yet taken by the recorder.
const ASKED: &str = "backfill-asked.json";

/// One play.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Play {
    /// When it started, or when it was first heard where the server did not say.
    pub(super) started: Instant,
    /// When it was last heard.
    pub(super) heard: Instant,
    /// The account it played under; none while members' history is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) account: Option<String>,
    /// What it played; none while members' history is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) item: Option<PlayedItem>,
    /// The furthest position heard, in whole seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) furthest: Option<u64>,
    /// How long the item runs, in whole seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) runtime: Option<u64>,
    /// Since when it has been paused, while it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) paused_since: Option<Instant>,
    /// How many seconds of it were counted as watched.
    pub(super) seconds: u64,
}

impl Play {
    /// Whether it is kept under a member.
    pub(super) const fn is_members(&self) -> bool {
        self.account.is_some() || self.item.is_some()
    }

    /// The same play, naming nobody and nothing.
    pub(super) fn unnamed(self) -> Self {
        Self {
            account: None,
            item: None,
            ..self
        }
    }
}

/// One day's totals, naming nobody.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Totals {
    /// How many plays started on it.
    pub(super) plays: u64,
    /// How many seconds were watched of them.
    pub(super) seconds: u64,
}

/// One day's file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Day {
    /// Each play that started on it, by its session id.
    pub(super) plays: BTreeMap<String, Play>,
    /// Its totals.
    pub(super) totals: Totals,
}

/// The play recorded last, and what the media server said of it when it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recorded {
    /// Its session id.
    pub(super) session: String,
    /// When it started, which names the day it is filed under.
    pub(super) filed: Instant,
    /// The account the server said it played under; none while members' history is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) account: Option<String>,
    /// The item the server said it played; none while members' history is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) item: Option<String>,
}

impl Recorded {
    /// The same play, naming nobody and nothing.
    pub(super) fn unnamed(self) -> Self {
        Self {
            account: None,
            item: None,
            ..self
        }
    }
}

/// What the recorder keeps of itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recorder {
    /// When it first listened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) listening_since: Option<Instant>,
    /// When a session was last heard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_heard: Option<Instant>,
    /// Whether the media server did not answer at the last wake.
    #[serde(default)]
    pub(super) unanswered: bool,
    /// The play recorded last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) recorded: Option<Recorded>,
    /// Whether the server keeps playback reporting.
    #[serde(default)]
    pub(super) reporting: PlaybackReporting,
    /// The start of the newest play the backfill has taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) reached: Option<Instant>,
    /// Whether the backfill has reached the newest play before the recorder listened.
    #[serde(default)]
    pub(super) done: bool,
}

/// Where the record is kept: the playback directory, and nothing where the context has no
/// layout.
pub(super) fn at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::layout(ctx).map(|paths| paths.playback())
}

/// The file `name` in the playback directory.
fn file(ctx: &Ctx, name: &str) -> Option<PathBuf> {
    at(ctx).map(|dir| dir.join(name))
}

/// The file of `day`.
fn day_file(ctx: &Ctx, day: Date) -> Option<PathBuf> {
    at(ctx).map(|dir| dir.join(DAYS).join(format!("{day}.{DAY_FILE}")))
}

/// What the recorder keeps of itself, or why it cannot be read.
pub(super) fn recorder(ctx: &Ctx) -> Result<Recorder, Box<Problem>> {
    crate::app::record::read(file(ctx, RECORDER).as_deref())
}

/// Keep what the recorder keeps of itself.
pub(super) fn keep_recorder(ctx: &Ctx, recorder: &Recorder) -> Result<(), Box<Problem>> {
    crate::app::record::keep(file(ctx, RECORDER).as_deref(), recorder)
}

/// The last proof, where one ran.
pub(super) fn proved(ctx: &Ctx) -> Option<Proved> {
    crate::app::record::kept(file(ctx, PROVED).as_deref())
}

/// Keep the last proof.
pub(super) fn keep_proved(ctx: &Ctx, proved: &Proved) -> Result<(), Box<Problem>> {
    crate::app::record::keep(file(ctx, PROVED).as_deref(), &Some(proved.clone()))
}

/// Each member who hid their history, or why that cannot be read.
pub(super) fn hidden(ctx: &Ctx) -> Result<BTreeSet<String>, Box<Problem>> {
    crate::app::record::read(file(ctx, HIDDEN).as_deref())
}

/// Keep who hid their history.
pub(super) fn keep_hidden(ctx: &Ctx, hidden: &BTreeSet<String>) -> Result<(), Box<Problem>> {
    crate::app::record::keep(file(ctx, HIDDEN).as_deref(), hidden)
}

/// Whether a backfill is asked for.
pub(super) fn asked(ctx: &Ctx) -> bool {
    crate::app::record::kept(file(ctx, ASKED).as_deref())
}

/// Ask for a backfill, or take one asked for.
pub(super) fn keep_asked(ctx: &Ctx, asked: bool) -> Result<(), Box<Problem>> {
    crate::app::record::keep(file(ctx, ASKED).as_deref(), &asked)
}

/// The record held until what is answered is let go of, so no other act changes a day between
/// its reading and its writing.
///
/// # Errors
///
/// Where there is nowhere to keep it, or it cannot be held.
pub(super) fn held(ctx: &Ctx) -> Result<Hold, Box<Problem>> {
    let path = file(ctx, RECORDER)
        .ok_or_else(|| Box::new(crate::config::store::Failure::Nowhere.problem()))?;
    Hold::taken(&path).map_err(|why| {
        let reason = why.to_string();
        Box::new(crate::config::store::Failure::NotWritten { path, reason }.problem())
    })
}

/// The file of `day`, or an empty day where there is none.
pub(super) fn day(ctx: &Ctx, day: Date) -> Result<Day, Box<Problem>> {
    crate::app::record::read(day_file(ctx, day).as_deref())
}

/// Keep the file of `day`.
pub(super) fn keep_day(ctx: &Ctx, on: Date, kept: &Day) -> Result<(), Box<Problem>> {
    crate::app::record::keep(day_file(ctx, on).as_deref(), kept)
}

/// Each day a file is kept for, oldest first.
pub(super) fn days(ctx: &Ctx) -> Vec<Date> {
    let Some(dir) = at(ctx).map(|dir| dir.join(DAYS)) else {
        return Vec::new();
    };
    let mut days: Vec<Date> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| dated(&entry.path()))
        .collect();
    days.sort();
    days
}

/// The day a file is the file of, where it is one.
fn dated(path: &Path) -> Option<Date> {
    (path.extension()? == DAY_FILE)
        .then(|| Date::parse(path.file_stem()?.to_str()?))
        .flatten()
}

/// Remove the file of `day`.
pub(super) fn forget_day(ctx: &Ctx, day: Date) {
    if let Some(path) = day_file(ctx, day) {
        let _ = std::fs::remove_file(path);
    }
}

/// What the media server said of one session, as the record keeps it: filed under `session`
/// on the day of `filed`.
pub(super) fn recorded_of(said: &Streaming, session: String, filed: Instant) -> Recorded {
    Recorded {
        session,
        filed,
        account: Some(said.account.clone()),
        item: Some(said.item.id.clone()),
    }
}
