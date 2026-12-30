//! The walled store of viewing history: one file a day under lemonfiber's data directory,
//! each holding the plays kept under a member that started on it and that day's totals, and
//! beside them what the recorder keeps of itself, the last proof, the backfill asked for and
//! whose history is hidden.
//!
//! A play kept under nobody has no row: it is in its day's totals alone. No row is named by
//! what was played or by the media server's session, so nothing kept says of two plays that
//! they were one member's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lemonfiber_manifest::Date;
use serde::{Deserialize, Serialize};

use super::super::Proved;
use crate::app::Ctx;
use crate::config::held::Hold;
use crate::error::{Diagnose as _, Problem};
use crate::instant::{Instant, DAY};
use crate::model::PlaybackReporting;
use crate::ports::service::PlayedItem;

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

/// One play kept under a member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Play {
    /// When it started, or when it was first heard where the server did not say.
    pub(super) started: Instant,
    /// When it was last heard under its member.
    pub(super) heard: Instant,
    /// The account it played under.
    pub(super) account: String,
    /// What it played.
    pub(super) item: PlayedItem,
    /// The furthest position heard, in whole seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) furthest: Option<u64>,
    /// How long the item runs, in whole seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) runtime: Option<u64>,
    /// How many seconds of it were counted as watched.
    pub(super) seconds: u64,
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
#[serde(from = "Written")]
pub(super) struct Day {
    /// Each play kept under a member that started on it, by its row.
    pub(super) plays: BTreeMap<String, Play>,
    /// Its totals.
    pub(super) totals: Totals,
    /// The start of the last day on which a play counted into it was heard under nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) unnamed: Option<Instant>,
    /// The start of the newest play the server reported that is counted into it, while the
    /// backfill runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) reported: Option<Instant>,
}

impl Day {
    /// Keep `play` under a row of its own, answering which.
    pub(super) fn keep(&mut self, play: Play) -> String {
        let started = play.started.seconds();
        let mut nth = 0_u64;
        while self.plays.contains_key(&row(started, nth)) {
            nth += 1;
        }
        let row = row(started, nth);
        self.plays.insert(row.clone(), play);
        row
    }

    /// Note that a play counted into it was heard at `at` under nobody.
    pub(super) fn heard_unnamed(&mut self, at: Instant) {
        self.unnamed = self.unnamed.max(Some(day_of(at)));
    }

    /// The same day with nothing left of it but its totals.
    pub(super) fn forgotten(mut self) -> Self {
        for play in std::mem::take(&mut self.plays).into_values() {
            self.heard_unnamed(play.heard);
        }
        self.reported = None;
        self
    }
}

/// The row of the `nth` play that started at `started`.
fn row(started: u64, nth: u64) -> String {
    format!("{started}:{nth}")
}

/// The start of the day `at` falls on.
pub(super) const fn day_of(at: Instant) -> Instant {
    at.earlier(at.seconds() % DAY)
}

/// A day's file as it is written: a play in it that names nobody is one more of the totals,
/// and each play that names somebody is under a row that says nothing of it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    plays: BTreeMap<String, serde_json::Value>,
    totals: Totals,
    #[serde(default)]
    unnamed: Option<Instant>,
    #[serde(default)]
    reported: Option<Instant>,
}

/// When a play was last heard, of one that names nobody.
#[derive(Deserialize)]
struct Heard {
    heard: Instant,
}

impl From<Written> for Day {
    fn from(written: Written) -> Self {
        let mut day = Self {
            plays: BTreeMap::new(),
            totals: written.totals,
            unnamed: written.unnamed,
            reported: written.reported,
        };
        for play in written.plays.into_values() {
            if let Ok(play) = Play::deserialize(&play) {
                day.keep(play);
            } else if let Ok(play) = Heard::deserialize(&play) {
                day.heard_unnamed(play.heard);
            }
        }
        day
    }
}

/// A session playing now, as far as counting it needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Running {
    /// The start of the day it is counted into.
    pub(super) counted: Instant,
    /// When it was last heard.
    pub(super) heard: Instant,
    /// Since when it has been paused, while it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) paused_since: Option<Instant>,
    /// The row it is kept under; none where it is kept under nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) row: Option<String>,
}

/// The play recorded last, and what the media server said of it when it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recorded {
    /// The start of the day it is counted into.
    pub(super) counted: Instant,
    /// Whose it is; none where it is kept under nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) named: Option<Said>,
}

/// What the media server said of a play kept under a member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Said {
    /// Its session id.
    pub(super) session: String,
    /// The row it is kept under.
    pub(super) row: String,
    /// The account the server said it played under.
    pub(super) account: String,
    /// The item the server said it played.
    pub(super) item: String,
}

/// The play recorded last, or none where what is written is not one.
fn as_recorded<'de, D: serde::Deserializer<'de>>(written: D) -> Result<Option<Recorded>, D::Error> {
    serde_json::Value::deserialize(written).map(|written| Recorded::deserialize(written).ok())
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
    #[serde(
        default,
        deserialize_with = "as_recorded",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) recorded: Option<Recorded>,
    /// When the history kept per member was last deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) deleted: Option<Instant>,
    /// The start of the last day a deletion could not read, whose plays name no title to
    /// library cleanup once its file is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) unread: Option<Instant>,
    /// Each session playing now, by its id, until it is gone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) running: BTreeMap<String, Running>,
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

impl Recorder {
    /// Name nobody and nothing any more: not the play recorded last, and none that is
    /// playing.
    pub(super) fn unname(&mut self) {
        if let Some(recorded) = self.recorded.as_mut() {
            recorded.named = None;
        }
        for running in self.running.values_mut() {
            running.row = None;
        }
    }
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
///
/// # Errors
///
/// Where the days are there and cannot be listed.
pub(super) fn days(ctx: &Ctx) -> Result<Vec<Date>, Box<Problem>> {
    let Some(dir) = at(ctx).map(|dir| dir.join(DAYS)) else {
        return Ok(Vec::new());
    };
    match std::fs::read_dir(&dir) {
        Ok(listed) => {
            let mut days: Vec<Date> = listed
                .flatten()
                .filter_map(|entry| dated(&entry.path()))
                .collect();
            days.sort();
            Ok(days)
        }
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(Box::new(
            crate::config::store::Failure::Unreadable {
                path: dir,
                reason: why.to_string(),
            }
            .problem(),
        )),
    }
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
