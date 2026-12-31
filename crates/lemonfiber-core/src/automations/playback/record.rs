//! The walled store of viewing history: one file a day under lemonfiber's data directory,
//! each holding the plays kept under a member that started on it and that day's totals, and
//! beside them what the recorder keeps of itself, the last proof, the backfill asked for and
//! whose history is hidden.
//!
//! A play kept under nobody has no row: it is in its day's totals alone. No row is named by
//! what was played or by the media server's session, so nothing kept says of two plays that
//! they were one member's.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use lemonfiber_manifest::Date;
use serde::{Deserialize, Serialize};

use super::super::Proved;
use super::listening::Unheard;
use crate::app::Ctx;
use crate::config::held::Hold;
use crate::error::{Diagnose as _, Problem};
use crate::instant::{Instant, DAY};
use crate::model::PlaybackReporting;
use crate::ports::service::{PlayedItem, Streaming};

/// The directory each day's file is in, under the playback directory.
const DAYS: &str = "days";

/// What a day's file is named after its day.
const DAY_FILE: &str = "json";

/// What a day's file that cannot be read is called after its own name, once put aside.
const ASIDE: &str = "unread";

/// What a day's file is called after its own name while it is written.
const WRITING: &str = "writing";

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
    /// The catalogue reference of the film, or of the series an episode is of, as the media
    /// server placed it when it played; none where it did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) reference: Option<i64>,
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
#[serde(try_from = "Written")]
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

    /// The same day with each play `goes` picks left in its totals alone, and how many did.
    pub(super) fn without(mut self, goes: &dyn Fn(&Play) -> bool) -> (Self, u64) {
        let mut gone = 0;
        for (row, play) in std::mem::take(&mut self.plays) {
            if goes(&play) {
                self.heard_unnamed(play.heard);
                gone += 1;
            } else {
                self.plays.insert(row, play);
            }
        }
        (self, gone)
    }

    /// When a play counted into it was last heard, to the day where that play names nobody.
    pub(super) fn last_heard(&self) -> Option<Instant> {
        let named = self.plays.values().map(|play| play.heard).max();
        named.max(self.unnamed.map(|day| day.later(DAY - 1)))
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

impl TryFrom<Written> for Day {
    type Error = String;

    fn try_from(written: Written) -> Result<Self, String> {
        let mut day = Self {
            plays: BTreeMap::new(),
            totals: written.totals,
            unnamed: written.unnamed,
            reported: written.reported,
        };
        for play in written.plays.into_values() {
            if let Ok(play) = Play::deserialize(&play) {
                day.keep(play);
            } else {
                let play = Heard::deserialize(&play)
                    .map_err(|why| format!("a play in it does not say when it was heard: {why}"))?;
                day.heard_unnamed(play.heard);
            }
        }
        Ok(day)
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
    /// How long what it plays runs, in whole seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) runtime: Option<u64>,
    /// The row it is kept under; none where it is kept under nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) row: Option<String>,
}

impl Running {
    /// Whether `session` may play what this is of, going by how long both run.
    pub(super) fn may_be(&self, session: &Streaming) -> bool {
        self.runtime.is_none() || session.runtime.is_none() || self.runtime == session.runtime
    }
}

/// The play recorded last, and what the media server said of it when it was. One written
/// otherwise names nobody, and is written as this one with the record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Recorded {
    /// The start of the day it is counted into.
    #[serde(default)]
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

/// What the recorder keeps of itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recorder {
    /// When it first listened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) listening_since: Option<Instant>,
    /// When it last woke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) woken: Option<Instant>,
    /// When the media server last answered what is playing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) answered: Option<Instant>,
    /// When a session was last heard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_heard: Option<Instant>,
    /// Whether the media server did not answer at the last wake.
    #[serde(default)]
    pub(super) unanswered: bool,
    /// Each stretch nobody listened in that the backfill has not filled, oldest first.
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    pub(super) unheard: VecDeque<Unheard>,
    /// When the clock was found to have jumped ahead, until a day has passed since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) jumped: Option<Instant>,
    /// The play recorded last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) recorded: Option<Recorded>,
    /// When the history kept per member was last deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) deleted: Option<Instant>,
    /// How many times it was deleted.
    #[serde(default)]
    pub(super) deletions: u64,
    /// Whether the last deletion is not finished.
    #[serde(default)]
    pub(super) forgetting: bool,
    /// When each member taken out lately was, by a digest of their account.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) left: BTreeMap<String, Instant>,
    /// The last moment on which a play may have been missed or lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) unsure: Option<Instant>,
    /// When a play counted into each day was last heard, by the day.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) heard: BTreeMap<String, Instant>,
    /// Each session playing now, by its id, until it is gone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) running: BTreeMap<String, Running>,
    /// Whether the server keeps playback reporting.
    #[serde(default)]
    pub(super) reporting: PlaybackReporting,
    /// The start of the newest play the backfill has taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) reached: Option<Instant>,
    /// Whether the backfill has nothing left to ask the server for: every stretch is filled,
    /// or the server keeps no playback reporting.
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

/// The file of the day `on`; one that cannot be read is put aside under another name, what was
/// played on it noted as not known, and an empty day answered.
///
/// # Errors
///
/// Where it cannot be read nor put aside.
pub(super) fn day_or_aside(
    ctx: &Ctx,
    recorder: &mut Recorder,
    on: Date,
) -> Result<Day, Box<Problem>> {
    let unread = match day(ctx, on) {
        Ok(day) => return Ok(day),
        Err(unread) => unread,
    };
    let path = day_file(ctx, on).unwrap_or_default();
    std::fs::rename(&path, beside(&path, ASIDE)).map_err(|_| unread)?;
    let heard = recorder.last_heard_on(on).unwrap_or_default();
    recorder.doubted(heard.max(ctx.stamp()));
    Ok(Day::default())
}

/// The file beside `path` that is called `ending` after its name.
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(ending);
    path.with_file_name(name)
}

/// Each file beside the days that is no day's own and ends in one of `endings`.
fn strays(ctx: &Ctx, endings: &[&str]) -> Vec<PathBuf> {
    let listed = at(ctx).map(|dir| std::fs::read_dir(dir.join(DAYS)));
    listed
        .and_then(Result::ok)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ending| endings.iter().any(|one| ending == *one))
        })
        .collect()
}

/// Remove what a write that was cut off left beside the days, and each day put aside that is
/// `old`.
pub(super) fn tidied(ctx: &Ctx, old: &dyn Fn(Date) -> bool) {
    let aside = strays(ctx, &[ASIDE]).into_iter().filter(|path| {
        let day = path.file_stem().map(Path::new).and_then(dated);
        day.is_some_and(old)
    });
    for path in strays(ctx, &[WRITING]).into_iter().chain(aside) {
        let _ = std::fs::remove_file(path);
    }
}

/// Remove each file beside the days that may hold one: what a write that was cut off left,
/// and each put aside. Answers those that could not be removed.
pub(super) fn cleared(ctx: &Ctx) -> Vec<PathBuf> {
    strays(ctx, &[WRITING, ASIDE])
        .into_iter()
        .filter(|path| std::fs::remove_file(path).is_err())
        .collect()
}

/// Remove what the recorder keeps of itself.
///
/// # Errors
///
/// Where it is there and cannot be removed.
pub(super) fn drop_recorder(ctx: &Ctx) -> std::io::Result<()> {
    std::fs::remove_file(file(ctx, RECORDER).unwrap_or_default())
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
