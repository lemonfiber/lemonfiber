use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use promql_parser::parser::ast::ExtensionExpr;
use promql_parser::parser::value::ValueType;
use promql_parser::parser::{Expr, Extension, StringLiteral};

use super::binary::{go_quote, written};
use super::calendar::Civil;
use super::eval::{merged, Evaluator, Gathered, Run};
use super::value::{almost_equal, go_format_v, go_search, Sample, Series, Value};
use super::{formatted, Answer, Fault, Query, Refused, Source, Stored};
use crate::day::{Point, STALE};
use crate::labels::Labels;

struct Memory(Vec<Stored>);

impl Source for Memory {
    fn select(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
        most: usize,
    ) -> Option<Vec<Stored>> {
        let mut out = Vec::new();
        let mut held = 0;
        for series in self.0.iter().filter(|series| wanted(&series.labels)) {
            let points: Vec<Point> = series
                .points
                .iter()
                .filter(|point| point.at_ms >= from_ms && point.at_ms <= to_ms)
                .copied()
                .collect();
            held += points.len();
            if !points.is_empty() {
                out.push(Stored {
                    labels: series.labels.clone(),
                    points,
                });
            }
        }
        (held <= most).then_some(out)
    }

    fn labelled(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
    ) -> std::collections::BTreeSet<Labels> {
        self.select(from_ms, to_ms, wanted, usize::MAX)
            .into_iter()
            .flatten()
            .map(|stored| stored.labels)
            .collect()
    }
}

fn labels(pairs: &[(&str, &str)]) -> Labels {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

fn stored(pairs: &[(&str, &str)], points: &[(i64, f64)]) -> Stored {
    Stored {
        labels: labels(pairs),
        points: points
            .iter()
            .map(|&(seconds, value)| Point {
                at_ms: seconds * 1000,
                value,
            })
            .collect(),
    }
}

fn every_minute(from: f64, step: f64, count: i64) -> Vec<(i64, f64)> {
    (0..count)
        .map(|index| (index * 60, from + step * super::value::float(index)))
        .collect()
}

fn store() -> Memory {
    let stale = f64::from_bits(STALE);
    Memory(vec![
        stored(
            &[
                ("__name__", "requests_total"),
                ("job", "api"),
                ("instance", "a"),
            ],
            &every_minute(0.0, 10.0, 11),
        ),
        stored(
            &[
                ("__name__", "requests_total"),
                ("job", "api"),
                ("instance", "b"),
            ],
            &every_minute(0.0, 20.0, 11),
        ),
        stored(
            &[
                ("__name__", "requests_total"),
                ("job", "web"),
                ("instance", "a"),
            ],
            &every_minute(0.0, 30.0, 11),
        ),
        stored(
            &[("__name__", "resets_total"), ("job", "r")],
            &[(0, 0.0), (60, 10.0), (120, 20.0), (180, 5.0), (240, 15.0)],
        ),
        stored(
            &[("__name__", "temperature"), ("room", "kitchen")],
            &[(0, 20.0), (60, 22.0), (120, 21.0), (180, 21.0)],
        ),
        stored(
            &[("__name__", "temperature"), ("room", "hall")],
            &[(0, 18.0), (60, 17.0), (120, 19.0), (180, 19.5)],
        ),
        stored(&[("__name__", "gone")], &[(0, 1.0), (60, stale)]),
        stored(&[("__name__", "odd")], &[(0, f64::NAN), (60, 1.0)]),
        stored(
            &[("__name__", "latency_bucket"), ("le", "0.1")],
            &[(0, 1.0), (60, 2.0)],
        ),
        stored(
            &[("__name__", "latency_bucket"), ("le", "0.5")],
            &[(0, 3.0), (60, 6.0)],
        ),
        stored(
            &[("__name__", "latency_bucket"), ("le", "1")],
            &[(0, 4.0), (60, 8.0)],
        ),
        stored(
            &[("__name__", "latency_bucket"), ("le", "+Inf")],
            &[(0, 5.0), (60, 10.0)],
        ),
        stored(
            &[("__name__", "latency_bucket"), ("le", "nope")],
            &[(0, 5.0), (60, 10.0)],
        ),
        stored(
            &[("__name__", "info"), ("version", "1.2"), ("job", "api")],
            &[(0, 1.0), (60, 1.0)],
        ),
        stored(
            &[
                ("__name__", "typed"),
                ("__type__", "counter"),
                ("__unit__", "seconds"),
                ("job", "t"),
            ],
            &[(0, 4.0)],
        ),
    ])
}

fn answered(query: &str, at_seconds: i64) -> Result<Answer, Refused> {
    Query::parse(query)?.instant(&store(), at_seconds * 1000)
}

fn shown(answer: &Answer) -> Vec<String> {
    match answer {
        Answer::Scalar(sample) => vec![formatted(sample.value)],
        Answer::Text { value, .. } => vec![value.clone()],
        Answer::Vector(samples) => samples
            .iter()
            .map(|sample| format!("{} {}", written(&sample.labels), formatted(sample.value)))
            .collect(),
        Answer::Matrix(series) => series
            .iter()
            .map(|each| {
                let points: Vec<String> = each
                    .points
                    .iter()
                    .map(|point| format!("{}:{}", point.at_ms / 1000, formatted(point.value)))
                    .collect();
                format!("{} {}", written(&each.labels), points.join(" "))
            })
            .collect(),
    }
}

fn at(query: &str, at_seconds: i64) -> Vec<String> {
    answered(query, at_seconds)
        .map_or_else(|refused| vec![refused.message], |answer| shown(&answer))
}

fn sorted_at(query: &str, at_seconds: i64) -> Vec<String> {
    let mut lines = at(query, at_seconds);
    lines.sort();
    lines
}

fn ranged(query: &str, from: i64, to: i64, step: i64) -> Vec<String> {
    Query::parse(query)
        .and_then(|parsed| parsed.range(&store(), from * 1000, to * 1000, step * 1000))
        .map_or_else(|refused| vec![refused.message], |answer| shown(&answer))
}

fn refused(query: &str) -> Refused {
    match Query::parse(query) {
        Ok(_) => Refused {
            fault: Fault::Timeout,
            message: format!("{query} was read"),
        },
        Err(refused) => refused,
    }
}

fn below_most() -> f64 {
    f64::from_bits(f64::MAX.to_bits() - 1)
}

fn close(query: &str, at_seconds: i64, expected: f64) {
    let value = match answered(query, at_seconds) {
        Ok(Answer::Vector(samples)) => samples.first().map_or(f64::INFINITY, |sample| sample.value),
        Ok(Answer::Scalar(sample)) => sample.value,
        _ => f64::INFINITY,
    };
    assert!(
        almost_equal(value, expected, 1e-9),
        "{query}: {value} is not {expected}"
    );
}

fn run(source: &dyn Source, most_samples: usize, deadline: Instant) -> Run<'_> {
    Run {
        source,
        windows: HashMap::new(),
        loaded: RefCell::new(HashMap::new()),
        deadline,
        most_samples,
        samples: Cell::new(0),
        query_start: 0,
        query_end: 0,
    }
}

fn parsed(query: &str) -> Expr {
    promql_parser::parser::parse(query)
        .unwrap_or(Expr::StringLiteral(StringLiteral { val: String::new() }))
}

mod folding;
mod functions;
mod reading;
mod running;
