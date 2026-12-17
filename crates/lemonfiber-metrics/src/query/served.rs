//! The evaluator behind Prometheus' HTTP API: an instant or a range query, or a read of the
//! labels and series the store holds, asked with the parameters Prometheus reads, in the
//! order it reads them, and answered or refused with the JSON it writes.

use std::fmt::Write as _;
use std::num::IntErrorKind;

use super::binary::go_quote;
use super::value::{go_int64, INT64_LIMIT};
use super::{Answer, Fault, Query, Refused, Source};
use crate::labels::Labels;

mod listing;
#[cfg(test)]
mod tests;

pub use listing::{label_values, labels, series, Bounds, Listed};

/// The most whole seconds a time is read at either side of the epoch, so that its
/// milliseconds are a whole number this side of overflowing.
const MOST_SECONDS: f64 = 9.2e15;

/// Nanoseconds in a millisecond.
const NANOS_PER_MILLI: i64 = 1_000_000;

/// Nanoseconds in a second, as a float.
const NANOS_PER_SECOND: f64 = 1e9;

/// Each unit a duration is written in, biggest first, and its nanoseconds.
const UNITS: [(&str, u64); 7] = [
    ("y", 365 * 24 * 3_600 * 1_000_000_000),
    ("w", 7 * 24 * 3_600 * 1_000_000_000),
    ("d", 24 * 3_600 * 1_000_000_000),
    ("h", 3_600 * 1_000_000_000),
    ("m", 60 * 1_000_000_000),
    ("s", 1_000_000_000),
    ("ms", 1_000_000),
];

/// The HTTP status Prometheus answers a query it answered with.
const ANSWERED: u16 = 200;

/// The warning Prometheus answers with where a limit left part of what was found out.
const TRUNCATED: &str = "results truncated due to limit";

/// What a read found, and whether the limit it was asked with left part of it out.
#[derive(Debug, Clone, PartialEq)]
pub struct Limited<T> {
    /// What it found, within the limit.
    pub found: T,
    /// Whether the limit left part of it out.
    pub truncated: bool,
}

/// What a success holds, written as the `data` of Prometheus' JSON.
pub trait Written {
    /// The JSON of the `data` this success is answered with.
    fn data(&self) -> String;
}

/// The HTTP status Prometheus answers a refusal of `fault` with.
const fn status(fault: Fault) -> u16 {
    match fault {
        Fault::BadData => 400,
        Fault::Execution => 422,
        Fault::Timeout => 503,
    }
}

/// What a read `evaluated` to, as Prometheus' HTTP API answers it: the status, and the
/// JSON of what it found or of its refusal.
#[must_use]
pub fn replied<T: Written>(evaluated: &Result<Limited<T>, Refused>) -> (u16, String) {
    match evaluated {
        Ok(limited) => (ANSWERED, succeeded(limited)),
        Err(refused) => (status(refused.fault), refusal(refused)),
    }
}

/// The JSON Prometheus answers a success with: its `data`, and a warning where the limit
/// left part of it out.
fn succeeded<T: Written>(limited: &Limited<T>) -> String {
    let warnings = if limited.truncated {
        format!(",\"warnings\":[{}]", json_string(TRUNCATED))
    } else {
        String::new()
    };
    format!(
        "{{\"status\":\"success\",\"data\":{}{warnings}}}",
        limited.found.data()
    )
}

/// The most results `limit` asks for, as Prometheus reads it: no limit where it is empty
/// or `0`.
fn most(limit: Option<&str>) -> Result<Option<usize>, Refused> {
    let text = limit.unwrap_or_default();
    if text.is_empty() {
        return Ok(None);
    }
    let most = text.parse::<i64>().map_err(|error| {
        let why = match error.kind() {
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => "value out of range",
            _ => "invalid syntax",
        };
        invalid(
            "limit",
            &format!("strconv.Atoi: parsing {}: {why}", go_quote(text)),
        )
    })?;
    if most < 0 {
        return Err(invalid("limit", "limit must be non-negative"));
    }
    Ok(usize::try_from(most).ok().filter(|most| *most > 0))
}

/// The first `most` of `found`, and whether that left any out.
fn kept<T>(mut found: Vec<T>, most: Option<usize>) -> (Vec<T>, bool) {
    let truncated = most.is_some_and(|most| found.len() > most);
    if let Some(most) = most {
        found.truncate(most);
    }
    (found, truncated)
}

/// `answer` within `most` results: a vector's samples or a matrix's series, as Prometheus
/// cuts one short; a scalar or a string as it is.
fn limited(answer: Answer, most: Option<usize>) -> Limited<Answer> {
    let (found, truncated) = match answer {
        Answer::Vector(samples) => {
            let (samples, truncated) = kept(samples, most);
            (Answer::Vector(samples), truncated)
        }
        Answer::Matrix(series) => {
            let (series, truncated) = kept(series, most);
            (Answer::Matrix(series), truncated)
        }
        whole => (whole, false),
    };
    Limited { found, truncated }
}

/// What `query` answers at `time`, or at `now_ms` where no time is given, within `limit`
/// results, as Prometheus' `/api/v1/query` reads its parameters.
///
/// # Errors
///
/// As [`Query::instant`], and `bad_data` where `limit` is not a limit or `time` not a time.
pub fn instant(
    source: &dyn Source,
    query: Option<&str>,
    time: Option<&str>,
    limit: Option<&str>,
    now_ms: i64,
) -> Result<Limited<Answer>, Refused> {
    let most = most(limit)?;
    let at_ms = match time.filter(|time| !time.is_empty()) {
        Some(time) => timestamp(time).map_err(|why| invalid("time", &why))?,
        None => now_ms,
    };
    let answer = Query::parse(query.unwrap_or_default())?.instant(source, at_ms)?;
    Ok(limited(answer, most))
}

/// What `query` answers at each `step` from `start` to `end`, within `limit` series, as
/// Prometheus' `/api/v1/query_range` reads its parameters.
///
/// # Errors
///
/// As [`Query::range`], and `bad_data` where the limit, a time or the step is not one.
pub fn range(
    source: &dyn Source,
    query: Option<&str>,
    start: Option<&str>,
    end: Option<&str>,
    step: Option<&str>,
    limit: Option<&str>,
) -> Result<Limited<Answer>, Refused> {
    let most = most(limit)?;
    let start_ms = timestamp(start.unwrap_or_default()).map_err(|why| invalid("start", &why))?;
    let end_ms = timestamp(end.unwrap_or_default()).map_err(|why| invalid("end", &why))?;
    super::ordered(start_ms, end_ms)?;
    let width = duration(step.unwrap_or_default()).map_err(|why| invalid("step", &why))?;
    let step_ms = width.div_euclid(NANOS_PER_MILLI);
    super::stepped(start_ms, end_ms, step_ms)?;
    let answer =
        Query::parse(query.unwrap_or_default())?.range(source, start_ms, end_ms, step_ms)?;
    Ok(limited(answer, most))
}

/// The refusal of `parameter`, for `why`.
fn invalid(parameter: &str, why: &str) -> Refused {
    Refused {
        fault: Fault::BadData,
        message: format!("invalid parameter {}: {why}", go_quote(parameter)),
    }
}

/// The milliseconds since the epoch `text` names, as seconds or as an RFC 3339 time.
fn timestamp(text: &str) -> Result<i64, String> {
    text.parse::<f64>()
        .ok()
        .map_or_else(|| rfc3339(text), seconds)
        .ok_or_else(|| format!("cannot parse {} to a valid timestamp", go_quote(text)))
}

/// The milliseconds `seconds` is, its fraction rounded to the millisecond as Prometheus
/// rounds it.
fn seconds(seconds: f64) -> Option<i64> {
    let whole = seconds.trunc();
    if whole.is_nan() || whole.abs() >= MOST_SECONDS {
        return None;
    }
    let fraction = ((seconds - whole) * 1000.0).round() / 1000.0;
    let nanos = go_int64(fraction * NANOS_PER_SECOND);
    Some(go_int64(whole) * 1000 + nanos.div_euclid(NANOS_PER_MILLI))
}

/// The milliseconds an RFC 3339 time names, read as Go's `time.Parse` reads one.
fn rfc3339(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let separated = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')]
        .iter()
        .all(|(at, separator)| bytes.get(*at) == Some(separator));
    let year = number(text.get(..4)?, 0, 9_999)?;
    let month = number(text.get(5..7)?, 1, 12)?;
    let day = number(text.get(8..10)?, 1, days_in(month, year))?;
    let hour = number(text.get(11..13)?, 0, 23)?;
    let minute = number(text.get(14..16)?, 0, 59)?;
    let second = number(text.get(17..19)?, 0, 59)?;
    let rest = text.get(19..).filter(|_| separated)?;
    let digits = rest.strip_prefix('.').map_or(0, |after| {
        after.bytes().take_while(u8::is_ascii_digit).count()
    });
    let (fraction, zone) = rest.split_at(if digits == 0 { 0 } else { digits + 1 });
    let nanos = fraction.get(1..).map_or(0, nanoseconds);
    let offset = offset(zone)?;
    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - offset;
    Some(seconds * 1000 + nanos / NANOS_PER_MILLI)
}

/// The nanoseconds a fraction of a second's digits name, past the ninth cut off.
fn nanoseconds(digits: &str) -> i64 {
    let mut nanos = 0;
    let mut scale = 100_000_000;
    for digit in digits.bytes().take(9) {
        nanos += i64::from(digit - b'0') * scale;
        scale /= 10;
    }
    nanos
}

/// The seconds a zone is ahead of UTC: `Z`, or `+hh:mm` or `-hh:mm`.
fn offset(zone: &str) -> Option<i64> {
    if zone == "Z" {
        return Some(0);
    }
    let bytes = zone.as_bytes();
    if bytes.len() != 6 || bytes.get(3) != Some(&b':') {
        return None;
    }
    let hours = number(zone.get(1..3)?, 0, 23)?;
    let minutes = number(zone.get(4..6)?, 0, 59)?;
    let ahead = (hours * 60 + minutes) * 60;
    match bytes.first() {
        Some(b'+') => Some(ahead),
        Some(b'-') => Some(-ahead),
        _ => None,
    }
}

/// `digits` as a number from `least` to `most`, where it is one.
fn number(digits: &str, least: i64, most: i64) -> Option<i64> {
    digits
        .bytes()
        .try_fold(0, |sum, digit| {
            digit
                .is_ascii_digit()
                .then(|| sum * 10 + i64::from(digit - b'0'))
        })
        .filter(|value| (least..=most).contains(value))
}

/// The days of `month` in `year`.
const fn days_in(month: i64, year: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The days from the epoch to a date, by Howard Hinnant's `days_from_civil`.
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let of_year = (153 * shifted + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_cycle - 719_468
}

/// The nanoseconds `text` names, as seconds or as a duration such as `1h30m`.
fn duration(text: &str) -> Result<i64, String> {
    if let Ok(seconds) = text.parse::<f64>() {
        let nanos = seconds * NANOS_PER_SECOND;
        return if nanos.is_nan() || !(-INT64_LIMIT..INT64_LIMIT).contains(&nanos) {
            Err(format!(
                "cannot parse {} to a valid duration. It overflows int64",
                go_quote(text)
            ))
        } else {
            Ok(go_int64(nanos))
        };
    }
    written(text).ok_or_else(|| format!("cannot parse {} to a valid duration", go_quote(text)))
}

/// The nanoseconds a duration such as `1h30m` names, its units biggest first, as
/// Prometheus reads one.
fn written(text: &str) -> Option<i64> {
    match text {
        "0" => return Some(0),
        "" => return None,
        _ => {}
    }
    let mut rest = text;
    let mut total: u64 = 0;
    let mut last = None;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let value: u64 = rest.get(..digits)?.parse().ok()?;
        rest = rest.get(digits..)?;
        let letters = rest
            .bytes()
            .take_while(|byte| !byte.is_ascii_digit())
            .count();
        let unit = rest.get(..letters)?;
        rest = rest.get(letters..)?;
        let (position, (_, nanos)) = UNITS
            .iter()
            .enumerate()
            .find(|(_, (name, _))| *name == unit)?;
        if last.is_some_and(|last| position <= last) {
            return None;
        }
        last = Some(position);
        total = value
            .checked_mul(*nanos)
            .and_then(|added| total.checked_add(added))?;
    }
    i64::try_from(total).ok()
}

impl Written for Answer {
    fn data(&self) -> String {
        answered(self)
    }
}

/// The `data` Prometheus answers `answer` with: its result type and its result.
fn answered(answer: &Answer) -> String {
    let mut out = format!("{{\"resultType\":\"{}\",\"result\":", answer.kind());
    match answer {
        Answer::Scalar(sample) => {
            out.push('[');
            out.push_str(&seconds_of(sample.at_ms).to_string());
            out.push_str(",\"");
            out.push_str(&go_fixed(sample.value));
            out.push_str("\"]");
        }
        Answer::Text { at_ms, value } => {
            out.push('[');
            out.push_str(&seconds_of(*at_ms).to_string());
            out.push(',');
            out.push_str(&json_string(value));
            out.push(']');
        }
        Answer::Vector(samples) => {
            out.push('[');
            for (index, sample) in samples.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str("{\"metric\":");
                out.push_str(&json_labels(&sample.labels));
                out.push_str(",\"value\":");
                out.push_str(&point(sample.at_ms, sample.value));
                out.push('}');
            }
            out.push(']');
        }
        Answer::Matrix(series) => {
            out.push('[');
            for (index, each) in series.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str("{\"metric\":");
                out.push_str(&json_labels(&each.labels));
                let points: Vec<String> = each
                    .points
                    .iter()
                    .map(|each| point(each.at_ms, each.value))
                    .collect();
                if !points.is_empty() {
                    out.push_str(",\"values\":[");
                    out.push_str(&points.join(","));
                    out.push(']');
                }
                out.push('}');
            }
            out.push(']');
        }
    }
    out.push('}');
    out
}

/// The JSON Prometheus refuses with `refused`.
fn refusal(refused: &Refused) -> String {
    format!(
        "{{\"status\":\"error\",\"errorType\":\"{}\",\"error\":{}}}",
        refused.fault.name(),
        json_string(&refused.message)
    )
}

/// One sample as Prometheus writes it in a vector or a matrix: `[seconds, "value"]`.
fn point(at_ms: i64, value: f64) -> String {
    format!("[{},\"{}\"]", timestamp_written(at_ms), marshalled(value))
}

/// Milliseconds written as seconds the way Prometheus writes a timestamp: whole seconds,
/// and the milliseconds as three digits where there are any.
fn timestamp_written(at_ms: i64) -> String {
    let sign = if at_ms < 0 { "-" } else { "" };
    let magnitude = at_ms.unsigned_abs();
    let fraction = magnitude % 1000;
    if fraction == 0 {
        format!("{sign}{}", magnitude / 1000)
    } else {
        format!("{sign}{}.{fraction:03}", magnitude / 1000)
    }
}

/// A value the way Prometheus writes one in a vector or a matrix: in full, or with an
/// exponent where it is very small or very large.
fn marshalled(value: f64) -> String {
    let size = value.abs();
    if size != 0.0 && !(1e-6..1e21).contains(&size) && size.is_finite() {
        go_exponent(value)
    } else {
        go_fixed(value)
    }
}

/// Go's `strconv.FormatFloat(value, 'f', -1, 64)`.
fn go_fixed(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_owned()
    } else if value.is_infinite() {
        if value > 0.0 { "+Inf" } else { "-Inf" }.to_owned()
    } else {
        format!("{value}")
    }
}

/// Go's `strconv.FormatFloat(value, 'e', -1, 64)`: its sign and at least two digits of
/// exponent always written.
fn go_exponent(value: f64) -> String {
    let written = format!("{value:e}");
    let (mantissa, exponent) = written.split_once('e').unwrap_or((&written, "0"));
    let (sign, digits) = exponent
        .strip_prefix('-')
        .map_or(("+", exponent), |digits| ("-", digits));
    format!("{mantissa}e{sign}{digits:0>2}")
}

/// Milliseconds as Go's float division by a thousand.
#[expect(
    clippy::cast_precision_loss,
    reason = "Go divides the milliseconds as a float64 the same way"
)]
fn seconds_of(at_ms: i64) -> f64 {
    at_ms as f64 / 1000.0
}

/// `labels` as a JSON object, in label order.
fn json_labels(labels: &Labels) -> String {
    let pairs: Vec<String> = labels
        .iter()
        .map(|(name, value)| format!("{}:{}", json_string(name), json_string(value)))
        .collect();
    format!("{{{}}}", pairs.join(","))
}

/// `text` as a JSON string.
fn json_string(text: &str) -> String {
    let mut out = String::from('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
