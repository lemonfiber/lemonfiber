//! The store: a directory a target under the metrics directory, each holding a file a day of
//! what its scrapes read, appended to at each scrape and deleted whole once older than the days
//! kept, and beside them why each target's last scrape failed, where it did.

use std::collections::{BTreeMap, HashMap};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use lemonfiber_manifest::Date;
use lemonfiber_metrics::day::{Day, Written};
use lemonfiber_metrics::labels::Labels;

use crate::app::Ctx;
use crate::config::held::Hold;

/// What a day's file is named after its day.
const DAY_FILE: &str = "lfm";

/// The lock the one scraper holds for as long as it runs.
const SCRAPER: &str = "scraper.lock";

/// Why each target's last scrape failed, where it did.
const FAILED: &str = "failed.json";

/// Each target's declared series its exporter types `counter`, as its last answer typed them.
const COUNTERS: &str = "counters.json";

/// The last proof of the pipeline.
const PROVED: &str = "proved.json";

/// What is written and taken away again to learn whether the store can be written.
const PROBE: &str = ".probe";

/// How many days back the store's growth is measured over.
const GROWTH_DAYS: i64 = 7;

/// Where the store is: the metrics directory, and nothing where the context has no layout.
pub(super) fn at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::layout(ctx).map(|paths| paths.metrics())
}

/// The file of `target`'s `day` in `store`.
fn day_file(store: &Path, target: &str, day: Date) -> PathBuf {
    store.join(target).join(named(day))
}

/// The name of a target's file of `day`.
fn named(day: Date) -> String {
    format!("{day}.{DAY_FILE}")
}

/// The day a file is the file of, where it is one.
fn dated(path: &Path) -> Option<Date> {
    (path.extension()? == DAY_FILE)
        .then(|| Date::parse(path.file_stem()?.to_str()?))
        .flatten()
}

/// Each day a file is kept for in `directory`, with its bytes, oldest first.
fn days_in(directory: &Path) -> Vec<(Date, u64)> {
    let mut days: Vec<(Date, u64)> = lemonfiber_platform::fs::listing(directory)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let day = dated(&entry.path())?;
            Some((day, entry.metadata().ok()?.len()))
        })
        .collect();
    days.sort_unstable();
    days
}

/// Each directory in `store`, a target's or one it held before.
fn directories(store: &Path) -> Vec<PathBuf> {
    lemonfiber_platform::fs::listing(store)
        .into_iter()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}

/// `target`'s `day` as its file holds it; an empty day where it holds none or cannot be read.
pub(super) fn day(store: &Path, target: &str, on: Date) -> Day {
    read(&day_file(store, target, on))
}

/// The day the file at `path` holds; an empty day where there is none or it cannot be read.
fn read(path: &Path) -> Day {
    lemonfiber_platform::fs::bytes(path).map_or_else(|_| Day::default(), |bytes| Day::read(&bytes))
}

/// Each day every target holds in `store` from `first` to `last`, either end open where
/// it is none, read one at a time.
pub(super) fn days_between(
    store: &Path,
    first: Option<Date>,
    last: Option<Date>,
) -> impl Iterator<Item = Day> {
    directories(store).into_iter().flat_map(move |directory| {
        days_in(&directory)
            .into_iter()
            .filter(move |(day, _)| {
                first.is_none_or(|first| *day >= first) && last.is_none_or(|last| *day <= last)
            })
            .map(move |(day, _)| read(&directory.join(named(day))))
    })
}

/// Whether the store can be written: a file put in it and taken away again.
pub(super) fn writable(store: &Path) -> bool {
    let probe = store.join(PROBE);
    let made = lemonfiber_platform::fs::private_directory(store, true);
    let _ = lemonfiber_platform::fs::remove_file(&probe);
    let written = made
        .and_then(|()| {
            lemonfiber_platform::fs::created(&probe, lemonfiber_platform::fs::OWNER_FILE)
        })
        .is_ok();
    let _ = lemonfiber_platform::fs::remove_file(&probe);
    written
}

/// The lock the one scraper holds, where it can be taken.
pub(super) fn held(store: &Path) -> Option<Hold> {
    Hold::tried(&store.join(SCRAPER))
}

/// Why each target's last scrape failed, where it did.
pub(super) fn failed(store: &Path) -> BTreeMap<String, String> {
    crate::app::record::kept(Some(&store.join(FAILED)))
}

/// Keep why each target's last scrape failed.
pub(super) fn keep_failed(store: &Path, failed: &BTreeMap<String, String>) {
    let _ = crate::app::record::keep(Some(&store.join(FAILED)), failed);
}

/// Each target's declared series its exporter typed `counter` when it last answered.
pub(super) fn counters(store: &Path) -> BTreeMap<String, std::collections::BTreeSet<String>> {
    crate::app::record::kept(Some(&store.join(COUNTERS)))
}

/// Keep each target's declared series its exporter typed `counter`, where they changed.
pub(super) fn keep_counters(
    store: &Path,
    counters: &BTreeMap<String, std::collections::BTreeSet<String>>,
) {
    if &self::counters(store) != counters {
        let _ = crate::app::record::keep(Some(&store.join(COUNTERS)), counters);
    }
}

/// The last proof of the pipeline, where one ran.
pub(super) fn proved(store: &Path) -> Option<super::proving::Kept> {
    crate::app::record::kept(Some(&store.join(PROVED)))
}

/// Keep the proof that ran.
///
/// # Errors
///
/// Where it cannot be written.
pub(super) fn keep_proved(
    store: &Path,
    proved: &super::proving::Kept,
) -> Result<(), Box<crate::error::Problem>> {
    crate::app::record::keep(Some(&store.join(PROVED)), proved)
}

/// The bytes the store holds.
pub(super) fn bytes(store: &Path) -> u64 {
    directories(store)
        .iter()
        .flat_map(|directory| days_in(directory))
        .map(|(_, bytes)| bytes)
        .sum()
}

/// The store's projected bytes: the bytes a day it held over the last seven days, today's
/// among them, carried over `keep` days.
pub(super) fn projected(store: &Path, today: Date, keep: u32) -> u64 {
    let mut by_day: BTreeMap<Date, u64> = BTreeMap::new();
    for (on, bytes) in directories(store)
        .iter()
        .flat_map(|directory| days_in(directory))
    {
        if on.days_until(today) < GROWTH_DAYS {
            *by_day.entry(on).or_default() += bytes;
        }
    }
    let held: u64 = by_day.values().sum();
    let days = u64::try_from(by_day.len()).unwrap_or(u64::MAX).max(1);
    held / days * u64::from(keep)
}

/// Delete every day's file older than the `keep` days up to `today`.
pub(super) fn forget_older(store: &Path, today: Date, keep: u32) {
    for directory in directories(store) {
        for (on, _) in days_in(&directory) {
            if on.days_until(today) >= i64::from(keep) {
                let _ = lemonfiber_platform::fs::remove_file(
                    directory.join(format!("{on}.{DAY_FILE}")),
                );
            }
        }
    }
}

/// The day each target's file is open on, as the scraper holds it between its scrapes.
#[derive(Debug, Default)]
pub(super) struct Open {
    /// Each target's day, by the target's service id.
    days: HashMap<String, (Date, Day)>,
}

impl Open {
    /// Append the scrape of `target` at `at_ms` on `on`, `samples` each a series, its value and
    /// the time it carries, to its file for that day.
    ///
    /// # Errors
    ///
    /// Where its directory or file cannot be written, or the file has gone; the day is read from its file again at
    /// the next scrape, so nothing written after a block that was lost is read against it.
    pub(super) fn append(
        &mut self,
        store: &Path,
        target: &str,
        on: Date,
        at_ms: i64,
        samples: &[(Labels, f64, Option<i64>)],
    ) -> std::io::Result<Written> {
        let path = day_file(store, target, on);
        let mut day = match self.days.remove(target) {
            Some((open, day)) if open == on => day,
            _ => opened(&store.join(target), &path)?,
        };
        let (block, written) = day.block(at_ms, samples);
        std::fs::symlink_metadata(&path)?;
        lemonfiber_platform::fs::opened(&path, lemonfiber_platform::fs::OWNER_FILE, true)
            .and_then(|mut file| file.write_all(&block))?;
        self.days.insert(target.to_owned(), (on, day));
        Ok(written)
    }
}

/// The day the file at `path` in `directory` holds, the file made where there is none and
/// cut back to its last whole block where one was cut short.
fn opened(directory: &Path, path: &Path) -> std::io::Result<Day> {
    lemonfiber_platform::fs::private_directory(directory, true)?;
    let mut file =
        lemonfiber_platform::fs::opened(path, lemonfiber_platform::fs::OWNER_FILE, false)?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut bytes)?;
    let day = Day::read(&bytes);
    let whole = u64::try_from(day.whole()).unwrap_or(u64::MAX);
    if file.metadata()?.len() > whole {
        file.set_len(whole)?;
    }
    Ok(day)
}
