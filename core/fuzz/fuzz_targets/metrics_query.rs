#![no_main]
//! A `PromQL` query arrives from whoever holds a key that reads metrics: every parse, and
//! every evaluation of what parses over a small store, instant and ranged, is fed here.

use std::collections::BTreeSet;

use lemonfiber_metrics::day::Point;
use lemonfiber_metrics::labels::Labels;
use lemonfiber_metrics::query::{Query, Source, Stored};
use libfuzzer_sys::fuzz_target;

struct Small(Vec<Stored>);

impl Source for Small {
    fn select(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
        most: usize,
    ) -> Option<Vec<Stored>> {
        let chosen: Vec<Stored> = self
            .0
            .iter()
            .filter(|series| wanted(&series.labels))
            .map(|series| Stored {
                labels: series.labels.clone(),
                points: series
                    .points
                    .iter()
                    .filter(|point| (from_ms..=to_ms).contains(&point.at_ms))
                    .copied()
                    .collect(),
            })
            .collect();
        let held: usize = chosen.iter().map(|series| series.points.len()).sum();
        (held <= most).then_some(chosen)
    }

    fn labelled(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
    ) -> BTreeSet<Labels> {
        self.0
            .iter()
            .filter(|series| {
                wanted(&series.labels)
                    && series
                        .points
                        .iter()
                        .any(|point| (from_ms..=to_ms).contains(&point.at_ms))
            })
            .map(|series| series.labels.clone())
            .collect()
    }
}

fn series(pairs: &[(&str, &str)], values: &[f64]) -> Stored {
    Stored {
        labels: pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        points: values
            .iter()
            .zip(0..)
            .map(|(value, minute)| Point {
                at_ms: minute * 60_000,
                value: *value,
            })
            .collect(),
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(query) = Query::parse(text) else {
        return;
    };
    let store = Small(vec![
        series(
            &[("__name__", "requests_total"), ("job", "api"), ("instance", "a")],
            &[0.0, 10.0, 20.0, 5.0, 15.0],
        ),
        series(
            &[("__name__", "requests_total"), ("job", "web"), ("instance", "b")],
            &[1.0, 2.0, f64::NAN, 4.0, f64::INFINITY],
        ),
        series(
            &[("__name__", "latency_bucket"), ("le", "0.5")],
            &[1.0, 2.0, 3.0],
        ),
        series(
            &[("__name__", "latency_bucket"), ("le", "+Inf")],
            &[2.0, 4.0, 6.0],
        ),
    ]);
    let _ = query.instant(&store, 120_000);
    let _ = query.range(&store, 0, 240_000, 60_000);
});
