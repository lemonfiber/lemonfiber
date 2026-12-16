//! One target's day file: append-only blocks, one a scrape, each declaring the series it
//! names for the first time and holding a sample of each series the scrape read.
//!
//! A block is its payload's length, the payload and the payload's checksum, so a block cut
//! short by a crash is told from a whole one and the file is read up to the last whole
//! block. In the payload, the scrape's time is held as its distance from the block before,
//! and each value as its distance from its series' value before where both are whole
//! numbers, as nothing where it did not change, and as its bits otherwise.

use std::collections::HashMap;

use crate::labels::Labels;

/// The most series one target's day holds; the rest a scrape reads are dropped and counted.
pub const MOST_SERIES: usize = 10_000;

/// The value Prometheus marks a series stale with: a NaN no arithmetic yields.
pub const STALE: u64 = 0x7ff0_0000_0000_0002;

/// The bytes a block's length is written in, before its payload.
const LENGTH: usize = 4;

/// The bytes a block's checksum is written in, after its payload.
const CHECKSUM: usize = 4;

/// A value the same as its series' value before.
const SAME: u8 = 0;

/// A whole value, as its distance from its series' whole value before.
const WHOLE: u8 = 1;

/// A value as its bits.
const BITS: u8 = 2;

/// Set on a value's tag where the sample carries a time of its own.
const TIMED: u8 = 0x80;

/// The largest whole number a value holds exactly.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// How far after its scrape a time an exporter carries may fall, in milliseconds, as
/// Prometheus bounds a scraped sample's time.
pub const MOST_AHEAD_MS: i64 = 10 * 60 * 1000;

/// How far before its scrape a time an exporter carries may fall, in milliseconds: half
/// Prometheus' default two-hour block range, behind which it takes no sample.
pub const MOST_BEHIND_MS: i64 = 60 * 60 * 1000;

/// One sample a series holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// When it was taken, in milliseconds since the epoch.
    pub at_ms: i64,
    /// Its value; [`STALE`]'s bits where the series went stale then.
    pub value: f64,
}

impl Point {
    /// Whether it marks its series stale.
    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.value.to_bits() == STALE
    }
}

/// What one scrape is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Written {
    /// How many series it read past [`MOST_SERIES`], dropped.
    pub dropped: usize,
    /// How many samples carried a time no later than their series' sample before, refused
    /// as Prometheus refuses a sample out of order.
    pub out_of_order: usize,
    /// How many samples carried a time more than [`MOST_AHEAD_MS`] after the scrape or more
    /// than [`MOST_BEHIND_MS`] before it, refused as Prometheus refuses a sample out of
    /// bounds.
    pub out_of_bounds: usize,
}

/// A target's day as its file holds it, and what the next block is written against.
#[derive(Debug, Clone, Default)]
pub struct Day {
    /// Each series, by the id its declaration gave it.
    series: Vec<Labels>,
    /// Each series' id.
    ids: HashMap<Labels, u32>,
    /// Each series' samples, by id.
    points: Vec<Vec<Point>>,
    /// Each series' value before, by id.
    last: Vec<f64>,
    /// The time of the block before.
    at_ms: Option<i64>,
    /// Each series the block before held a sample of, by id.
    present: Vec<u32>,
    /// How many series the day's scrapes dropped.
    dropped: usize,
    /// The bytes of the file up to the end of its last whole block.
    whole: usize,
}

impl Day {
    /// The day `bytes` hold, read up to the last whole block.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Self {
        let mut day = Self::default();
        while let Some(read) = day.next_block(bytes) {
            day.whole = read;
        }
        day
    }

    /// The bytes of its file that are whole blocks; anything after them is cut short.
    #[must_use]
    pub const fn whole(&self) -> usize {
        self.whole
    }

    /// Each series and its samples, in time order.
    pub fn series(&self) -> impl Iterator<Item = (&Labels, &[Point])> {
        self.series
            .iter()
            .zip(self.points.iter().map(Vec::as_slice))
    }

    /// How many series the day's scrapes dropped past [`MOST_SERIES`].
    #[must_use]
    pub const fn dropped(&self) -> usize {
        self.dropped
    }

    /// The time of its last scrape.
    #[must_use]
    pub const fn last_scrape(&self) -> Option<i64> {
        self.at_ms
    }

    /// The block one scrape at `at_ms` is appended as, `samples` each a series, its value
    /// and the time it carries, where it carries one; every series the block before held
    /// and this one does not is marked stale.
    pub fn block(
        &mut self,
        at_ms: i64,
        samples: &[(Labels, f64, Option<i64>)],
    ) -> (Vec<u8>, Written) {
        let mut written = Written::default();
        let mut declared: Vec<&Labels> = Vec::new();
        let mut pending: HashMap<&Labels, u32> = HashMap::new();
        let mut held: Vec<(u32, f64, Option<i64>, i64)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (labels, value, own) in samples {
            let offset = own.map(|own| bounded(own, at_ms));
            if offset == Some(None) {
                written.out_of_bounds += 1;
                continue;
            }
            let offset = offset.flatten();
            let id = if let Some(id) = self.ids.get(labels).or_else(|| pending.get(labels)) {
                *id
            } else if self.series.len() + declared.len() < MOST_SERIES {
                let id = u32::try_from(self.series.len() + declared.len()).unwrap_or(u32::MAX);
                declared.push(labels);
                pending.insert(labels, id);
                id
            } else {
                written.dropped += 1;
                continue;
            };
            let at = own.unwrap_or(at_ms);
            let before = self
                .points_of(id)
                .and_then(|points| points.last())
                .map(|point| point.at_ms);
            if before.is_some_and(|before| at <= before) || !seen.insert(id) {
                written.out_of_order += 1;
                continue;
            }
            held.push((id, *value, offset, at));
        }
        held.extend(
            self.gone(&seen, at_ms)
                .into_iter()
                .map(|id| (id, f64::from_bits(STALE), None, at_ms)),
        );
        let mut payload = Vec::new();
        put_signed(&mut payload, at_ms.wrapping_sub(self.at_ms.unwrap_or(0)));
        put(&mut payload, written.dropped as u64);
        put(&mut payload, declared.len() as u64);
        for labels in &declared {
            put(&mut payload, labels.len() as u64);
            for (name, value) in *labels {
                put_text(&mut payload, name);
                put_text(&mut payload, value);
            }
        }
        put(&mut payload, held.len() as u64);
        let declared: Vec<Labels> = declared.into_iter().cloned().collect();
        for labels in declared {
            self.declare(labels);
        }
        for (id, value, own, at) in &held {
            put(&mut payload, u64::from(*id));
            let before = self.last.get(*id as usize).copied().unwrap_or(0.0);
            put_value(&mut payload, before, *value, *own);
            self.hold(*id, *at, *value);
        }
        self.at_ms = Some(at_ms);
        self.present = held
            .iter()
            .filter(|(_, value, ..)| value.to_bits() != STALE)
            .map(|(id, ..)| *id)
            .collect();
        self.dropped += written.dropped;
        let block = framed(&payload);
        self.whole += block.len();
        (block, written)
    }

    /// Each series the block before held that `seen` does not, and whose last point is
    /// before `at_ms` and not already stale.
    fn gone(&self, seen: &std::collections::HashSet<u32>, at_ms: i64) -> Vec<u32> {
        self.present
            .iter()
            .copied()
            .filter(|id| !seen.contains(id))
            .filter(|id| {
                self.points_of(*id)
                    .and_then(|points| points.last())
                    .is_some_and(|point| point.at_ms < at_ms && !point.is_stale())
            })
            .collect()
    }

    /// The block starting at [`Self::whole`] read into the day, and where it ends; nothing
    /// where none whole starts there.
    fn next_block(&mut self, bytes: &[u8]) -> Option<usize> {
        let start = self.whole;
        let length = bytes.get(start..start + LENGTH)?;
        let length = u32::from_le_bytes(length.try_into().ok()?) as usize;
        let payload = bytes.get(start + LENGTH..start + LENGTH + length)?;
        let stored = bytes.get(start + LENGTH + length..start + LENGTH + length + CHECKSUM)?;
        if u32::from_le_bytes(stored.try_into().ok()?) != checksum(payload) {
            return None;
        }
        let mut reading = Reading {
            bytes: payload,
            at: 0,
        };
        let at_ms = self.at_ms.unwrap_or(0).wrapping_add(reading.signed()?);
        let dropped = usize::try_from(reading.next()?).ok()?;
        let mut declared = Vec::new();
        for _ in 0..reading.next()? {
            let mut labels = Labels::new();
            for _ in 0..reading.next()? {
                let name = reading.text()?;
                labels.insert(name, reading.text()?);
            }
            declared.push(labels);
        }
        let mut held = Vec::new();
        let mut last = self.last.clone();
        last.resize(self.series.len() + declared.len(), 0.0);
        for _ in 0..reading.next()? {
            let id = u32::try_from(reading.next()?).ok()?;
            let tag = reading.byte()?;
            let before = *last.get(id as usize)?;
            let value = match tag & !TIMED {
                SAME => before,
                WHOLE => whole_after(before, reading.signed()?)?,
                BITS => f64::from_bits(u64::from_le_bytes(reading.take(8)?.try_into().ok()?)),
                _ => return None,
            };
            let at = if tag & TIMED == 0 {
                at_ms
            } else {
                at_ms.checked_add(reading.signed()?)?
            };
            *last.get_mut(id as usize)? = value;
            held.push((id, at, value));
        }
        if reading.at != payload.len() {
            return None;
        }
        for labels in declared {
            self.declare(labels);
        }
        for (id, at, value) in &held {
            self.hold(*id, *at, *value);
        }
        self.at_ms = Some(at_ms);
        self.dropped += dropped;
        self.present = held
            .iter()
            .filter(|(.., value)| value.to_bits() != STALE)
            .map(|(id, ..)| *id)
            .collect();
        Some(start + LENGTH + length + CHECKSUM)
    }

    fn declare(&mut self, labels: Labels) {
        let id = u32::try_from(self.series.len()).unwrap_or(u32::MAX);
        self.ids.insert(labels.clone(), id);
        self.series.push(labels);
        self.points.push(Vec::new());
        self.last.push(0.0);
    }

    fn hold(&mut self, id: u32, at_ms: i64, value: f64) {
        if let Some(points) = self.points.get_mut(id as usize) {
            points.push(Point { at_ms, value });
        }
        if let Some(last) = self.last.get_mut(id as usize) {
            *last = value;
        }
    }

    fn points_of(&self, id: u32) -> Option<&Vec<Point>> {
        self.points.get(id as usize)
    }
}

/// `value` written after `before`: the same, a whole distance from it, or its bits, then
/// the offset of the time it carries where it carries one.
fn put_value(into: &mut Vec<u8>, before: f64, value: f64, offset: Option<i64>) {
    let timed = if offset.is_some() { TIMED } else { 0 };
    if value.to_bits() == before.to_bits() {
        into.push(SAME | timed);
    } else if let Some(distance) = whole_distance(before, value) {
        into.push(WHOLE | timed);
        put_signed(into, distance);
    } else {
        into.push(BITS | timed);
        into.extend_from_slice(&value.to_bits().to_le_bytes());
    }
    if let Some(offset) = offset {
        put_signed(into, offset);
    }
}

/// `payload` framed as a block: its length, itself, and its checksum.
fn framed(payload: &[u8]) -> Vec<u8> {
    let mut block = Vec::with_capacity(LENGTH + payload.len() + CHECKSUM);
    block.extend_from_slice(
        &u32::try_from(payload.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    block.extend_from_slice(payload);
    block.extend_from_slice(&checksum(payload).to_le_bytes());
    block
}

/// How far `own` falls from the scrape at `at_ms`, where it is within the bounds a sample's
/// time is held to.
fn bounded(own: i64, at_ms: i64) -> Option<i64> {
    own.checked_sub(at_ms)
        .filter(|offset| (-MOST_BEHIND_MS..=MOST_AHEAD_MS).contains(offset))
}

/// The distance from `before` to `value` where both are whole numbers held exactly.
fn whole_distance(before: f64, value: f64) -> Option<i64> {
    let exact = |one: f64| {
        (one.abs() <= EXACT && one.fract() == 0.0 && one.to_bits() != (-0.0_f64).to_bits()).then(
            || {
                #[expect(clippy::cast_possible_truncation, reason = "whole and within 2^53")]
                let whole = one as i64;
                whole
            },
        )
    };
    exact(value)?.checked_sub(exact(before)?)
}

/// The whole value `distance` past `before`.
fn whole_after(before: f64, distance: i64) -> Option<f64> {
    let exact = before.abs() <= EXACT && before.fract() == 0.0;
    #[expect(clippy::cast_possible_truncation, reason = "whole and within 2^53")]
    let whole = exact.then_some(before as i64)?.checked_add(distance)?;
    #[expect(clippy::cast_precision_loss, reason = "the writer held it exactly")]
    let after = whole as f64;
    Some(after)
}

/// FNV-1a over `bytes`.
fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

fn put(into: &mut Vec<u8>, mut value: u64) {
    loop {
        let low = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            into.push(low);
            return;
        }
        into.push(low | 0x80);
    }
}

fn put_signed(into: &mut Vec<u8>, value: i64) {
    #[expect(clippy::cast_sign_loss, reason = "zigzag keeps every bit")]
    let zigzag = ((value << 1) ^ (value >> 63)) as u64;
    put(into, zigzag);
}

fn put_text(into: &mut Vec<u8>, text: &str) {
    put(into, text.len() as u64);
    into.extend_from_slice(text.as_bytes());
}

/// A payload read from the front.
struct Reading<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reading<'a> {
    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let taken = self.bytes.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(taken)
    }

    fn next(&mut self) -> Option<u64> {
        let mut value = 0_u64;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            value |= u64::from(byte & 0x7f).checked_shl(shift)?;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn signed(&mut self) -> Option<i64> {
        let zigzag = self.next()?;
        #[expect(clippy::cast_possible_wrap, reason = "zigzag keeps every bit")]
        let value = ((zigzag >> 1) as i64) ^ -((zigzag & 1) as i64);
        Some(value)
    }

    fn text(&mut self) -> Option<String> {
        let length = usize::try_from(self.next()?).ok()?;
        String::from_utf8(self.take(length)?.to_vec()).ok()
    }
}

#[cfg(test)]
mod tests;
