//! Aggregation operators: series grouped by or without labels, and each group's samples
//! at a step folded into one, or the k largest or smallest of them kept.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use promql_parser::label::Labels as Names;
use promql_parser::parser::token::{
    T_AVG, T_BOTTOMK, T_COUNT, T_COUNT_VALUES, T_GROUP, T_MAX, T_MIN, T_QUANTILE, T_STDDEV,
    T_STDVAR, T_SUM, T_TOPK,
};
use promql_parser::parser::{AggregateExpr, Expr, LabelModifier};

use super::binary::go_quote;
use super::eval::{failed, Evaluator, Gathered};
use super::quantile::quantile;
use super::value::{
    go_format, go_format_v, go_int64, is_metadata, kahan_inc, Sample, Series, Value,
};
use super::Refused;
use crate::labels::Labels;

/// How series are grouped: by these labels only, or without these and the name.
struct Grouping<'g> {
    without: bool,
    names: &'g [String],
}

impl Grouping<'_> {
    fn of(modifier: Option<&LabelModifier>) -> Grouping<'_> {
        match modifier {
            Some(LabelModifier::Include(Names { labels })) => Grouping {
                without: false,
                names: labels,
            },
            Some(LabelModifier::Exclude(Names { labels })) => Grouping {
                without: true,
                names: labels,
            },
            None => Grouping {
                without: false,
                names: &[],
            },
        }
    }

    fn labels(&self, labels: &Labels) -> Labels {
        labels
            .iter()
            .filter(|(name, _)| {
                if self.without {
                    !is_metadata(name) && !self.names.contains(name)
                } else {
                    self.names.contains(name)
                }
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }
}

/// What `aggregate` answers at every step.
pub(crate) fn evaluate(
    evaluator: &Evaluator<'_, '_>,
    aggregate: &AggregateExpr,
) -> Result<Value, Refused> {
    let grouping = Grouping::of(aggregate.modifier.as_ref());
    let op = aggregate.op.id();
    if op == T_COUNT_VALUES {
        return count_values(evaluator, aggregate, &grouping).map(Value::Series);
    }
    let parameter = Parameter::of(evaluator, aggregate.param.as_deref())?;
    let input = evaluator.series(&aggregate.expr)?;
    if op == T_TOPK || op == T_BOTTOMK {
        return ranked(evaluator, op == T_TOPK, &grouping, &input, parameter).map(Value::Series);
    }
    folded(evaluator, op, &grouping, &input, parameter).map(Value::Series)
}

/// An aggregation's numeric parameter over the steps, as Prometheus reads it.
#[derive(Default)]
struct Parameter {
    values: Vec<f64>,
    next: usize,
    constant: Option<f64>,
    least: f64,
    most: f64,
    any_nan: bool,
}

impl Parameter {
    fn of(evaluator: &Evaluator<'_, '_>, expr: Option<&Expr>) -> Result<Self, Refused> {
        let Some(expr) = expr else {
            return Ok(Self::default());
        };
        let values: Vec<f64> = evaluator
            .series(expr)?
            .into_iter()
            .next()
            .map(|first| first.points.iter().map(|point| point.value).collect())
            .unwrap_or_default();
        if matches!(expr, Expr::NumberLiteral(_)) {
            let value = values.first().copied().unwrap_or(0.0);
            return Ok(Self {
                values,
                next: 0,
                constant: Some(value),
                least: value,
                most: value,
                any_nan: value.is_nan(),
            });
        }
        let mut parameter = Self {
            least: f64::MAX,
            most: -f64::MAX,
            ..Self::default()
        };
        for value in &values {
            parameter.most = super::value::go_max(parameter.most, *value);
            parameter.least = super::value::go_min(parameter.least, *value);
            parameter.any_nan |= value.is_nan();
        }
        parameter.values = values;
        Ok(parameter)
    }

    fn next(&mut self) -> f64 {
        if let Some(constant) = self.constant {
            return constant;
        }
        let value = self.values.get(self.next).copied().unwrap_or(0.0);
        self.next += 1;
        value
    }
}

/// Each series' group, in the order groups first appear, with the group's labels.
fn grouped(grouping: &Grouping<'_>, input: &[Series]) -> (Vec<usize>, Vec<Labels>) {
    let mut index: HashMap<Labels, usize> = HashMap::new();
    let mut labels = Vec::new();
    let of = input
        .iter()
        .map(|series| {
            let key = grouping.labels(&series.labels);
            *index.entry(key.clone()).or_insert_with(|| {
                labels.push(key);
                labels.len() - 1
            })
        })
        .collect();
    (of, labels)
}

/// One group's running fold at a step.
#[derive(Clone, Default)]
struct Group {
    seen: bool,
    value: f64,
    mean: f64,
    compensation: f64,
    count: f64,
    incremental: bool,
    values: Vec<f64>,
}

fn folded(
    evaluator: &Evaluator<'_, '_>,
    op: u16,
    grouping: &Grouping<'_>,
    input: &[Series],
    mut parameter: Parameter,
) -> Result<Vec<Series>, Refused> {
    let (of, labels) = grouped(grouping, input);
    let mut out: Vec<Series> = labels
        .into_iter()
        .map(|labels| Series {
            labels,
            points: Vec::new(),
        })
        .collect();
    let mut cursors = vec![0; input.len()];
    for at in evaluator.steps() {
        evaluator.in_time()?;
        let q = parameter.next();
        let mut groups = vec![Group::default(); out.len()];
        for ((series, cursor), group) in input.iter().zip(&mut cursors).zip(&of) {
            let Some(point) = series.points.get(*cursor).filter(|point| point.at_ms == at) else {
                continue;
            };
            *cursor += 1;
            groups
                .get_mut(*group)
                .into_iter()
                .for_each(|group| fold(op, group, point.value));
        }
        let mut held = 0;
        for (group, series) in groups.into_iter().zip(&mut out) {
            if group.seen {
                series.points.push(crate::day::Point {
                    at_ms: at,
                    value: settled(op, group, q),
                });
                held += 1;
            }
        }
        evaluator.hold(held)?;
    }
    out.retain(|series| !series.points.is_empty());
    Ok(out)
}

fn fold(op: u16, group: &mut Group, value: f64) {
    if !group.seen {
        *group = Group {
            seen: true,
            value,
            mean: value,
            count: 1.0,
            ..Group::default()
        };
        match op {
            T_STDVAR | T_STDDEV => {
                group.value = if value.is_nan() || value.is_infinite() {
                    f64::NAN
                } else {
                    0.0
                };
            }
            T_QUANTILE => group.values = vec![value],
            T_GROUP => group.value = 1.0,
            _ => {}
        }
        return;
    }
    match op {
        T_SUM => {
            (group.value, group.compensation) = kahan_inc(value, group.value, group.compensation);
        }
        T_AVG => {
            group.count += 1.0;
            if !group.incremental {
                let (sum, compensation) = kahan_inc(value, group.value, group.compensation);
                if !sum.is_infinite() {
                    (group.value, group.compensation) = (sum, compensation);
                    return;
                }
                group.incremental = true;
                group.mean = group.value / (group.count - 1.0);
                group.compensation /= group.count - 1.0;
            }
            let q = (group.count - 1.0) / group.count;
            (group.mean, group.compensation) =
                kahan_inc(value / group.count, q * group.mean, q * group.compensation);
        }
        T_MAX => {
            if group.value < value || group.value.is_nan() {
                group.value = value;
            }
        }
        T_MIN => {
            if group.value > value || group.value.is_nan() {
                group.value = value;
            }
        }
        T_COUNT => group.count += 1.0,
        T_STDVAR | T_STDDEV => {
            group.count += 1.0;
            let delta = value - group.mean;
            group.mean += delta / group.count;
            group.value += delta * (value - group.mean);
        }
        T_QUANTILE => group.values.push(value),
        _ => {}
    }
}

fn settled(op: u16, mut group: Group, q: f64) -> f64 {
    match op {
        T_AVG if group.incremental => group.mean + group.compensation,
        T_AVG => group.value / group.count + group.compensation / group.count,
        T_COUNT => group.count,
        T_STDVAR => group.value / group.count,
        T_STDDEV => (group.value / group.count).sqrt(),
        T_QUANTILE => quantile(q, &mut group.values),
        T_SUM => group.value + group.compensation,
        _ => group.value,
    }
}

/// A group's samples kept in order of rank.
type Ranking = Heap<fn(f64, f64) -> bool>;

/// Go's `container/heap` over samples, ordered by `less`.
struct Heap<F: Fn(f64, f64) -> bool> {
    items: Vec<Sample>,
    less: F,
}

impl<F: Fn(f64, f64) -> bool> Heap<F> {
    fn is_less(&self, i: usize, j: usize) -> bool {
        self.items
            .get(i)
            .zip(self.items.get(j))
            .is_some_and(|(a, b)| (self.less)(a.value, b.value))
    }

    fn push(&mut self, sample: Sample) {
        self.items.push(sample);
        self.up(self.items.len() - 1);
    }

    fn up(&mut self, mut j: usize) {
        while j > 0 {
            let i = (j - 1) / 2;
            if !self.is_less(j, i) {
                break;
            }
            self.items.swap(i, j);
            j = i;
        }
    }

    fn down(&mut self, start: usize) -> bool {
        let n = self.items.len();
        let mut i = start;
        loop {
            let left = 2 * i + 1;
            if left >= n {
                break;
            }
            let mut j = left;
            if left + 1 < n && self.is_less(left + 1, left) {
                j = left + 1;
            }
            if !self.is_less(j, i) {
                break;
            }
            self.items.swap(i, j);
            i = j;
        }
        i > start
    }

    fn fix(&mut self, i: usize) {
        if !self.down(i) {
            self.up(i);
        }
    }
}

fn ranked(
    evaluator: &Evaluator<'_, '_>,
    top: bool,
    grouping: &Grouping<'_>,
    input: &[Series],
    mut parameter: Parameter,
) -> Result<Vec<Series>, Refused> {
    if parameter.most < 1.0 {
        return Ok(Vec::new());
    }
    within_int64(&parameter)?;
    let (of, _) = grouped(grouping, input);
    let mut cursors = vec![0; input.len()];
    let mut gathered = Gathered::default();
    let less: fn(f64, f64) -> bool = if top {
        |a, b| a.is_nan() || a < b
    } else {
        |a, b| a.is_nan() || a > b
    };
    for at in evaluator.steps() {
        evaluator.in_time()?;
        let k = go_int64(parameter.next()).min(i64::try_from(input.len()).unwrap_or(i64::MAX));
        let mut heaps: BTreeMap<usize, Ranking> = BTreeMap::new();
        let mut empty = false;
        for ((series, cursor), group) in input.iter().zip(&mut cursors).zip(&of) {
            let Some(point) = series.points.get(*cursor).filter(|point| point.at_ms == at) else {
                continue;
            };
            *cursor += 1;
            if k < 1 {
                empty = true;
                continue;
            }
            let sample = Sample {
                labels: series.labels.clone(),
                at_ms: at,
                value: point.value,
            };
            let heap = heaps.entry(*group).or_insert_with(|| Heap {
                items: Vec::new(),
                less,
            });
            offered(heap, sample, usize::try_from(k).unwrap_or(usize::MAX), top);
        }
        if empty {
            continue;
        }
        let mut step = Vec::new();
        for mut heap in heaps.into_values() {
            heap.items.sort_by(|a, b| descending(top, a.value, b.value));
            step.extend(heap.items);
        }
        evaluator.hold(step.len())?;
        gathered.add(at, step)?;
    }
    Ok(gathered.series)
}

/// Where `parameter` is a number of series `topk` and `bottomk` can take, as Go's `int64`
/// holds it.
fn within_int64(parameter: &Parameter) -> Result<(), Refused> {
    if parameter.any_nan {
        return Err(failed("Parameter value is NaN"));
    }
    if parameter.least <= -9_223_372_036_854_775_808.0 {
        return Err(failed(format!(
            "Scalar value {} underflows int64",
            go_format_v(parameter.least)
        )));
    }
    if parameter.most >= 9_223_372_036_854_775_807.0 {
        return Err(failed(format!(
            "Scalar value {} overflows int64",
            go_format_v(parameter.most)
        )));
    }
    Ok(())
}

/// `sample` taken into `heap`, which holds at most `k`: added while there is room, and
/// otherwise in place of the root where it ranks past it.
fn offered(heap: &mut Ranking, sample: Sample, k: usize, top: bool) {
    if heap.items.len() < k {
        heap.push(sample);
    } else if let Some(root) = heap
        .items
        .first_mut()
        .filter(|root| ranks_past(top, root.value, sample.value))
    {
        *root = sample;
        if k > 1 {
            heap.fix(0);
        }
    }
}

/// Whether `value` ranks past `root` for `topk`, or `bottomk`: a number past `NaN`.
fn ranks_past(top: bool, root: f64, value: f64) -> bool {
    (if top { root < value } else { root > value }) || (root.is_nan() && !value.is_nan())
}

/// The order `topk` answers in, largest first, or `bottomk`'s, smallest first; `NaN` last.
pub(super) fn descending(top: bool, a: f64, b: f64) -> Ordering {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) if top => b.partial_cmp(&a).unwrap_or(Ordering::Equal),
        (false, false) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
    }
}

fn count_values(
    evaluator: &Evaluator<'_, '_>,
    aggregate: &AggregateExpr,
    grouping: &Grouping<'_>,
) -> Result<Vec<Series>, Refused> {
    let label = aggregate
        .param
        .as_deref()
        .map_or("", |param| super::functions::text(param))
        .to_owned();
    if label.is_empty() {
        return Err(failed(format!("invalid label name {}", go_quote(&label))));
    }
    let mut names: Vec<String> = grouping.names.to_vec();
    if !grouping.without {
        names.push(label.clone());
    }
    let grouping = Grouping {
        without: grouping.without,
        names: &names,
    };
    let input = evaluator.series(&aggregate.expr)?;
    evaluator.each_step(&[input], |_, vectors| {
        let mut counts: Vec<(Labels, f64)> = Vec::new();
        let mut index: HashMap<Labels, usize> = HashMap::new();
        for sample in super::binary::side(vectors, 0) {
            let mut labels = sample.labels.clone();
            labels.insert(label.clone(), go_format(sample.value));
            let key = grouping.labels(&labels);
            if let Some(count) = index.get(&key).and_then(|&at| counts.get_mut(at)) {
                count.1 += 1.0;
            } else {
                index.insert(key.clone(), counts.len());
                counts.push((key, 1.0));
            }
        }
        Ok(counts
            .into_iter()
            .map(|(labels, value)| Sample {
                labels,
                at_ms: 0,
                value,
            })
            .collect())
    })
}
