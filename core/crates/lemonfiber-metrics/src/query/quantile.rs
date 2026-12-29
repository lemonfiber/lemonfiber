//! Quantiles: of a set of values, and of a classic histogram's cumulative buckets.

use super::value::{almost_equal, counted, go_compare, go_int64, go_max, go_min, go_search};

/// Bucket counts closer than this, relative to their size, are taken as equal.
const SMALL_DELTA: f64 = 1e-12;

/// The `q` quantile of `values`, interpolated between the two values around its rank.
pub(crate) fn quantile(q: f64, values: &mut [f64]) -> f64 {
    if values.is_empty() || q.is_nan() {
        return f64::NAN;
    }
    if q < 0.0 {
        return f64::NEG_INFINITY;
    }
    if q > 1.0 {
        return f64::INFINITY;
    }
    values.sort_by(|a, b| go_compare(*a, *b));
    let n = counted(values.len());
    let rank = q * (n - 1.0);
    let lower_index = go_max(0.0, rank.floor());
    let upper_index = go_min(n - 1.0, lower_index + 1.0);
    let weight = rank - rank.floor();
    let at = |index: f64| {
        usize::try_from(go_int64(index))
            .ok()
            .and_then(|index| values.get(index))
            .copied()
            .unwrap_or(f64::NAN)
    };
    if weight == 0.0 {
        return at(lower_index);
    }
    let (lower, upper) = (at(lower_index), at(upper_index));
    if lower.to_bits() == upper.to_bits() {
        return lower;
    }
    lower * (1.0 - weight) + upper * weight
}

/// One classic histogram bucket: its upper bound and the observations at or below it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bucket {
    pub upper: f64,
    pub count: f64,
}

/// The `q` quantile of a classic histogram, interpolated linearly within the bucket its
/// rank falls in.
pub(crate) fn bucket_quantile(q: f64, buckets: &mut Vec<Bucket>) -> f64 {
    if q.is_nan() {
        return f64::NAN;
    }
    if q < 0.0 {
        return f64::NEG_INFINITY;
    }
    if q > 1.0 {
        return f64::INFINITY;
    }
    buckets.sort_by(|a, b| {
        a.upper
            .partial_cmp(&b.upper)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if buckets
        .last()
        .is_none_or(|last| last.upper != f64::INFINITY)
    {
        return f64::NAN;
    }
    coalesce(buckets);
    monotonic(buckets);
    let (Some(&last), Some(&before_last)) = (
        buckets.last(),
        buckets.len().checked_sub(2).and_then(|at| buckets.get(at)),
    ) else {
        return f64::NAN;
    };
    let observations = last.count;
    if observations == 0.0 {
        return f64::NAN;
    }
    let mut rank = q * observations;
    let b = go_search(buckets.len() - 1, |index| {
        buckets
            .get(index)
            .is_some_and(|bucket| bucket.count >= rank)
    });
    if b == buckets.len() - 1 {
        return before_last.upper;
    }
    let bucket = buckets.get(b).copied().unwrap_or(last);
    let previous = b.checked_sub(1).and_then(|at| buckets.get(at)).copied();
    if previous.is_none() && bucket.upper <= 0.0 {
        return bucket.upper;
    }
    let mut count = bucket.count;
    let mut start = 0.0;
    if let Some(previous) = previous {
        start = previous.upper;
        count -= previous.count;
        rank -= previous.count;
    }
    start + (bucket.upper - start) * (rank / count)
}

/// Buckets of one upper bound summed into one.
#[expect(
    clippy::float_cmp,
    reason = "buckets share a bound only where the bounds are equal"
)]
fn coalesce(buckets: &mut Vec<Bucket>) {
    let mut out: Vec<Bucket> = Vec::with_capacity(buckets.len());
    for bucket in buckets.drain(..) {
        match out.last_mut() {
            Some(last) if last.upper == bucket.upper => last.count += bucket.count,
            _ => out.push(bucket),
        }
    }
    *buckets = out;
}

/// Each bucket's count raised to the one before it, where it is lower or all but equal.
#[expect(
    clippy::float_cmp,
    reason = "an unchanged count is skipped before any margin is asked about"
)]
fn monotonic(buckets: &mut [Bucket]) {
    let mut previous = buckets.first().map_or(0.0, |first| first.count);
    for bucket in buckets.iter_mut().skip(1) {
        let current = bucket.count;
        if current == previous {
            continue;
        }
        if almost_equal(previous, current, SMALL_DELTA) || current < previous {
            bucket.count = previous;
            continue;
        }
        previous = current;
    }
}
