//! What an expression answers between its steps, and the float arithmetic `PromQL` is
//! defined in: Go's, whose `math.Max`, `math.Min`, conversions and sort order differ from
//! Rust's at `NaN`, and the compensated sum Prometheus adds with.

use std::cmp::Ordering;

use crate::day::Point;
use crate::labels::{Labels, NAME};

/// A series as an expression answers it: its labels and a point a step.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Series {
    pub labels: Labels,
    pub points: Vec<Point>,
}

/// One series' value at one step.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sample {
    pub labels: Labels,
    pub at_ms: i64,
    pub value: f64,
}

/// What an expression answers: series over the steps, or a string.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Series(Vec<Series>),
    Text(String),
}

/// `labels` with the series' name, type and unit taken off.
pub(crate) fn nameless(mut labels: Labels) -> Labels {
    labels.retain(|name, _| !is_metadata(name));
    labels
}

/// The labels Prometheus drops with a series' name: the name, its type and its unit.
const METADATA: [&str; 3] = [NAME, "__type__", "__unit__"];

/// Whether `name` is one of the labels dropped with a series' name.
pub(crate) fn is_metadata(name: &str) -> bool {
    METADATA.contains(&name)
}

/// Go's `math.Max`: `NaN` wins, and +0 over -0.
#[expect(
    clippy::float_cmp,
    reason = "Go's math.Max tells the zeros apart only once they compare equal"
)]
pub(crate) fn go_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { b } else { a };
    }
    if a > b {
        a
    } else {
        b
    }
}

/// Go's `math.Min`: `NaN` wins, and -0 over +0.
#[expect(
    clippy::float_cmp,
    reason = "Go's math.Min tells the zeros apart only once they compare equal"
)]
pub(crate) fn go_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b {
        a
    } else {
        b
    }
}

/// Go's `cmp.Compare` on floats: `NaN` before every number, and -0 equal to +0.
pub(crate) fn go_compare(a: f64, b: f64) -> Ordering {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
    }
}

/// Two to the sixty-third: the first float past `int64`'s largest value.
pub(crate) const INT64_LIMIT: f64 = 9_223_372_036_854_775_808.0;

/// Go's conversion of a float to `int64` on amd64: `NaN` and values past either end give
/// the smallest `int64`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Go truncates toward zero the same way, and the range is checked first"
)]
pub(crate) fn go_int64(value: f64) -> i64 {
    if !(-INT64_LIMIT..INT64_LIMIT).contains(&value) {
        return i64::MIN;
    }
    value as i64
}

/// Go's `float64` of an `int64`: the nearest float, as `PromQL` reads a timestamp or count.
#[expect(
    clippy::cast_precision_loss,
    reason = "Go's float64 conversion rounds the same way"
)]
pub(crate) const fn float(whole: i64) -> f64 {
    whole as f64
}

/// A count as a float, as Go's `float64(len(...))` reads it.
pub(crate) fn counted(count: usize) -> f64 {
    float(i64::try_from(count).unwrap_or(i64::MAX))
}

/// A whole number of milliseconds in seconds.
pub(crate) fn seconds(milliseconds: i64) -> f64 {
    float(milliseconds) / 1000.0
}

/// Prometheus' compensated sum: `inc` added to `sum`, with what rounding lost carried in `c`.
pub(crate) fn kahan_inc(inc: f64, sum: f64, c: f64) -> (f64, f64) {
    let t = sum + inc;
    let c = if t.is_infinite() {
        0.0
    } else if sum.abs() >= inc.abs() {
        c + ((sum - t) + inc)
    } else {
        c + ((inc - t) + sum)
    };
    (t, c)
}

/// Prometheus' near equality: within `epsilon` of each other, relative to their size.
#[expect(
    clippy::float_cmp,
    reason = "equal values are equal before any margin is asked about"
)]
pub(crate) fn almost_equal(a: f64, b: f64, epsilon: f64) -> bool {
    let stale = |v: f64| v.to_bits() == crate::day::STALE;
    if stale(a) || stale(b) {
        return stale(a) && stale(b);
    }
    if a.is_nan() && b.is_nan() {
        return true;
    }
    if a == b {
        return true;
    }
    let smallest_normal = f64::from_bits(0x0010_0000_0000_0000);
    let sum = a.abs() + b.abs();
    let difference = (a - b).abs();
    if a == 0.0 || b == 0.0 || sum < smallest_normal {
        return difference < epsilon * smallest_normal;
    }
    difference / sum.min(f64::MAX) < epsilon
}

/// Go's `strconv.FormatFloat(f, 'f', -1, 64)`: the shortest decimal that reads back as
/// `value`, never in exponent form.
pub(crate) fn go_format(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_owned()
    } else if value.is_infinite() {
        if value > 0.0 { "+Inf" } else { "-Inf" }.to_owned()
    } else {
        format!("{value}")
    }
}

/// Go's `%v` of a float: the shortest digits that read back as `value`, in exponent form
/// where the exponent is below -4 or at least 6.
pub(crate) fn go_format_v(value: f64) -> String {
    if !value.is_finite() || value == 0.0 {
        return go_format(value);
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if (-4..6).contains(&exponent) {
        return go_format(value);
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{:02}", exponent.abs())
}

/// Go's `sort.Search`: the smallest index below `n` that `holds`, or `n`, found by the same
/// halving Go does, so a predicate that is not monotone lands where Go's lands.
pub(crate) fn go_search(n: usize, holds: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, n);
    while low < high {
        let middle = low + (high - low) / 2;
        if holds(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}
