//! Aggregations, range functions, absence and subqueries, step by step.

use super::*;

#[test]
fn aggregations_fold_each_group() {
    let cases = [
        ("sum(requests_total)", 60, vec!["{} 60"]),
        (
            "sum by (job) (requests_total)",
            60,
            vec!["{job=\"api\"} 30", "{job=\"web\"} 30"],
        ),
        (
            "sum without (instance) (requests_total)",
            60,
            vec!["{job=\"api\"} 30", "{job=\"web\"} 30"],
        ),
        ("sum without (job) (typed)", 0, vec!["{} 4"]),
        ("avg(temperature)", 0, vec!["{} 19"]),
        ("min(temperature)", 0, vec!["{} 18"]),
        ("max(temperature)", 0, vec!["{} 20"]),
        ("count(temperature)", 0, vec!["{} 2"]),
        ("group(temperature)", 0, vec!["{} 1"]),
        ("stdvar(temperature)", 0, vec!["{} 1"]),
        ("stddev(temperature)", 0, vec!["{} 1"]),
        ("quantile(0.5, temperature)", 0, vec!["{} 19"]),
        ("max(odd)", 0, vec!["{} NaN"]),
        ("min(odd or temperature)", 0, vec!["{} 18"]),
        ("max(odd or temperature)", 0, vec!["{} 20"]),
        ("stddev(odd)", 0, vec!["{} NaN"]),
    ];
    for (query, seconds, expected) in cases {
        assert_eq!(sorted_at(query, seconds), expected, "{query}");
    }
    assert_eq!(ranged("count(temperature)", 0, 600, 300), ["{} 0:2 300:2"]);
}

#[test]
fn an_average_past_the_float_range_is_taken_incrementally() {
    let big = Memory(vec![
        stored(&[("__name__", "big"), ("n", "1")], &[(0, f64::MAX)]),
        stored(&[("__name__", "big"), ("n", "2")], &[(0, f64::MAX)]),
        stored(&[("__name__", "big"), ("n", "3")], &[(0, f64::MAX)]),
    ]);
    let answer = Query::parse("avg(big)").and_then(|query| query.instant(&big, 0));
    assert_eq!(
        answer.map(|answer| shown(&answer)).ok(),
        Some(vec![format!("{{}} {}", formatted(below_most()))])
    );
    let answer = Query::parse("avg_over_time(big{n=\"1\"}[1m] @ 0) + 0")
        .and_then(|query| query.instant(&big, 0));
    assert_eq!(
        answer.map(|answer| shown(&answer)).ok(),
        Some(vec![format!("{{n=\"1\"}} {}", formatted(f64::MAX))])
    );
}

#[test]
fn topk_ranks_largest_first_and_bottomk_smallest_first_and_nan_last_from_either_side() {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let descending = crate::query::aggregate::descending;
    assert_eq!(
        [
            descending(true, 2.0, 1.0),
            descending(true, 1.0, 2.0),
            descending(false, 1.0, 2.0),
            descending(false, 2.0, 1.0),
        ],
        [Less, Greater, Less, Greater]
    );
    for top in [true, false] {
        assert_eq!(
            [
                descending(top, f64::NAN, 1.0),
                descending(top, 1.0, f64::NAN),
                descending(top, f64::NAN, f64::NAN),
            ],
            [Greater, Less, Equal]
        );
    }
}

#[test]
fn topk_and_bottomk_rank_within_each_group() {
    assert_eq!(
        at("topk(1, requests_total)", 60),
        ["{__name__=\"requests_total\", instance=\"a\", job=\"web\"} 30"]
    );
    assert_eq!(
        at("bottomk(1, requests_total)", 60),
        ["{__name__=\"requests_total\", instance=\"a\", job=\"api\"} 10"]
    );
    assert_eq!(
        at("topk by (job) (1, requests_total)", 60),
        [
            "{__name__=\"requests_total\", instance=\"b\", job=\"api\"} 20",
            "{__name__=\"requests_total\", instance=\"a\", job=\"web\"} 30"
        ]
    );
    assert_eq!(
        at("topk(2, requests_total)", 120),
        [
            "{__name__=\"requests_total\", instance=\"a\", job=\"web\"} 60",
            "{__name__=\"requests_total\", instance=\"b\", job=\"api\"} 40"
        ]
    );
    assert_eq!(
        at("bottomk(3, odd or temperature)", 0),
        [
            "{__name__=\"temperature\", room=\"hall\"} 18",
            "{__name__=\"temperature\", room=\"kitchen\"} 20",
            "{__name__=\"odd\"} NaN"
        ]
    );
    assert_eq!(
        at("topk(1, odd or temperature)", 0),
        ["{__name__=\"temperature\", room=\"kitchen\"} 20"]
    );
    assert_eq!(
        sorted_at(
            "topk(3, odd or label_replace(odd, \"copy\", \"1\", \"\", \"\"))",
            0
        ),
        [
            "{__name__=\"odd\", copy=\"1\"} NaN",
            "{__name__=\"odd\"} NaN"
        ]
    );
    assert_eq!(at("topk(2, odd or temperature)", 0).len(), 2);
    assert!(at("topk(0, temperature)", 0).is_empty());
    assert_eq!(
        at("topk(scalar(odd), temperature)", 0),
        ["Parameter value is NaN"]
    );
    assert_eq!(
        ranged(
            "topk((scalar(temperature{room=\"hall\"}) - 17.5) * 4e19, temperature)",
            0,
            60,
            60
        ),
        ["Scalar value -2e+19 underflows int64"]
    );
    assert_eq!(
        at("topk(1e19, temperature)", 0),
        ["Scalar value 1e+19 overflows int64"]
    );
    assert_eq!(
        at("topk(scalar(nothing), temperature)", 0),
        ["Parameter value is NaN"]
    );
    assert_eq!(
        ranged(
            "topk(scalar(temperature{room=\"hall\"}) - 17, temperature)",
            0,
            60,
            60
        ),
        ["{__name__=\"temperature\", room=\"kitchen\"} 0:20"]
    );
    assert_eq!(
        ranged(
            "topk(scalar(temperature{room=\"hall\"}) - 20, temperature)",
            0,
            60,
            60
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        ranged("topk(scalar(gone) + 1, temperature)", 0, 120, 60),
        ["Parameter value is NaN"]
    );
}

#[test]
fn a_heap_restores_its_order_after_any_change() {
    let values = [5.0, 3.0, 8.0, 1.0, 9.0, 2.0, 7.0, 4.5];
    let ranked: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(index, value)| format!("{{n=\"{index}\"}} {value}"))
        .collect();
    let memory = Memory(
        values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                stored(
                    &[("__name__", "v"), ("n", &index.to_string())],
                    &[(0, *value)],
                )
            })
            .collect(),
    );
    let answer = Query::parse("bottomk(4, v)").and_then(|query| query.instant(&memory, 0));
    let lines = answer.map(|answer| shown(&answer)).unwrap_or_default();
    assert_eq!(lines.len(), 4);
    assert!(
        lines.iter().all(|line| line.contains("\"v\"")),
        "{lines:?} {ranked:?}"
    );
    let values: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.rsplit(' ').next())
        .collect();
    assert_eq!(values, ["1", "2", "3", "4.5"]);
}

#[test]
fn count_values_counts_each_value_as_a_label() {
    assert_eq!(
        sorted_at("count_values(\"value\", temperature)", 120),
        ["{value=\"19\"} 1", "{value=\"21\"} 1"]
    );
    assert_eq!(
        sorted_at("count_values without (room) (\"value\", temperature)", 180),
        ["{value=\"19.5\"} 1", "{value=\"21\"} 1"]
    );
    assert_eq!(
        at("count_values(\"\", temperature)", 0),
        ["invalid label name \"\""]
    );
    assert_eq!(
        sorted_at("count_values((\"value\"), temperature)", 120),
        ["{value=\"19\"} 1", "{value=\"21\"} 1"]
    );
    assert_eq!(
        at("count_values(\"value\", requests_total)", 0),
        ["{value=\"0\"} 3"]
    );
}

#[test]
fn topk_and_bottomk_rank_nan_last_and_pass_over_a_step_a_series_is_missing_from() {
    assert_eq!(
        at("topk(1, {__name__=~\"odd|temperature\"})", 0),
        ["{__name__=\"temperature\", room=\"kitchen\"} 20"]
    );
    assert_eq!(
        at("bottomk(1, {__name__=~\"odd|temperature\"})", 0),
        ["{__name__=\"temperature\", room=\"hall\"} 18"]
    );
    assert_eq!(
        ranged("topk(1, gone)", 0, 60, 60),
        ["{__name__=\"gone\"} 0:1"]
    );
}

#[test]
fn range_functions_fold_the_samples_before_each_step() {
    let cases = [
        (
            "rate(requests_total{job=\"api\", instance=\"a\"}[5m])",
            600,
            1.0 / 6.0,
        ),
        (
            "increase(requests_total{job=\"api\", instance=\"a\"}[5m])",
            600,
            50.0,
        ),
        (
            "delta(temperature{room=\"hall\"}[3m])",
            180,
            2.5 * 180.0 / 120.0,
        ),
        ("irate(resets_total[2m])", 240, 10.0 / 60.0),
        ("irate(resets_total[2m])", 180, 5.0 / 60.0),
        ("idelta(resets_total[2m])", 180, -15.0),
        ("increase(resets_total[5m])", 240, 35.0),
        ("increase(resets_total[5m])", 400, 15.0 * 170.0 / 120.0),
        ("rate(resets_total[5m])", 400, 15.0 * 170.0 / 120.0 / 300.0),
        ("resets(resets_total[5m])", 240, 1.0),
        ("changes(temperature{room=\"kitchen\"}[5m])", 180, 2.0),
        ("avg_over_time(temperature{room=\"hall\"}[5m])", 180, 18.375),
        ("sum_over_time(temperature{room=\"hall\"}[5m])", 180, 73.5),
        ("count_over_time(temperature{room=\"hall\"}[5m])", 180, 4.0),
        ("min_over_time(temperature{room=\"hall\"}[5m])", 180, 17.0),
        ("max_over_time(temperature{room=\"hall\"}[5m])", 180, 19.5),
        ("last_over_time(temperature{room=\"hall\"}[5m])", 180, 19.5),
        ("first_over_time(temperature{room=\"hall\"}[5m])", 180, 18.0),
        (
            "present_over_time(temperature{room=\"hall\"}[5m])",
            180,
            1.0,
        ),
        (
            "stdvar_over_time(temperature{room=\"hall\"}[5m])",
            180,
            0.921_875,
        ),
        (
            "stddev_over_time(temperature{room=\"hall\"}[5m])",
            180,
            0.921_875_f64.sqrt(),
        ),
        (
            "quantile_over_time(0.5, temperature{room=\"hall\"}[5m])",
            180,
            18.5,
        ),
        (
            "deriv(requests_total{job=\"api\", instance=\"a\"}[5m])",
            600,
            1.0 / 6.0,
        ),
        (
            "predict_linear(requests_total{job=\"api\", instance=\"a\"}[5m], 60)",
            600,
            110.0,
        ),
        ("deriv(temperature{room=\"kitchen\"}[2m])", 180, 0.0),
        ("min_over_time(odd[2m])", 60, 1.0),
        ("max_over_time(odd[2m])", 60, 1.0),
    ];
    for (query, seconds, expected) in cases {
        close(query, seconds, expected);
    }
    assert_eq!(
        at("last_over_time(temperature{room=\"hall\"}[1m])", 60),
        ["{__name__=\"temperature\", room=\"hall\"} 17"]
    );
    assert!(at("rate(temperature{room=\"hall\"}[1m])", 60).is_empty());
    assert!(at("irate(temperature{room=\"hall\"}[1m])", 60).is_empty());
    assert!(at("deriv(temperature{room=\"hall\"}[1m])", 60).is_empty());
    assert!(at("predict_linear(temperature{room=\"hall\"}[1m], 1)", 60).is_empty());
    assert_eq!(at("rate({__name__=~\"temperature|requests_total\", room=\"hall\"}[5m]) or rate(temperature{room=\"hall\"}[5m])", 180).len(), 1);
    assert_eq!(
        at("sum_over_time({__name__=~\"gone|odd\"}[5m])", 30),
        ["vector cannot contain metrics with the same labelset"]
    );
}

#[test]
fn range_functions_handle_what_prometheus_handles_at_the_edges() {
    let edges = Memory(vec![
        stored(
            &[("__name__", "big")],
            &[(0, f64::MAX), (60, f64::MAX), (120, f64::MAX)],
        ),
        stored(
            &[("__name__", "flat")],
            &[(0, f64::INFINITY), (60, f64::INFINITY)],
        ),
        stored(&[("__name__", "same")], &[(0, 1.0), (0, 2.0)]),
        stored(
            &[("__name__", "sparse")],
            &[(0, 0.0), (300, 10.0), (310, 20.0)],
        ),
        stored(&[("__name__", "falling")], &[(0, 10.0), (60, 4.0)]),
    ]);
    let value = |query: &str, seconds: i64| {
        Query::parse(query)
            .and_then(|parsed| parsed.instant(&edges, seconds * 1000))
            .map(|answer| shown(&answer))
            .unwrap_or_default()
    };
    assert_eq!(value("sum_over_time(big[5m])", 120), ["{} +Inf"]);
    assert_eq!(
        value("avg_over_time(big[5m])", 120),
        [format!("{{}} {}", formatted(below_most()))]
    );
    assert_eq!(value("deriv(flat[5m])", 60), ["{} NaN"]);
    assert!(value("irate(same[5m])", 60).is_empty());
    assert_eq!(value("increase(sparse[10m])", 310), ["{} 20"]);
    assert!(value("delta(falling[1m] @ 60)", 0).is_empty());
    assert_eq!(value("delta(falling[2m] @ 60)", 0), ["{} -12"]);
}

#[test]
fn absent_answers_one_where_nothing_matches() {
    assert_eq!(
        at(
            "absent(nothing{job=\"x\", job=\"y\", env=\"p\", host=~\"h\", __type__=\"gauge\"})",
            0
        ),
        ["{env=\"p\"} 1"]
    );
    assert!(at("absent(temperature)", 0).is_empty());
    assert_eq!(at("absent(sum(nothing))", 0), ["{} 1"]);
    assert_eq!(
        at("absent_over_time(nothing{job=\"x\"}[1m])", 0),
        ["{job=\"x\"} 1"]
    );
    assert!(at("absent_over_time(temperature[1m])", 0).is_empty());
    assert_eq!(
        ranged("absent_over_time(gone[1m])", 0, 180, 60),
        ["{} 60:1 120:1 180:1"]
    );
    let between = Memory(vec![
        stored(&[("__name__", "early")], &[(0, 1.0), (60, 1.0)]),
        stored(&[("__name__", "late")], &[(120, 1.0)]),
    ]);
    let together = Query::parse("absent_over_time({__name__=~\"early|late\"}[1m])")
        .and_then(|query| query.range(&between, 0, 120_000, 60_000))
        .map(|answer| shown(&answer));
    assert_eq!(together, Ok(Vec::new()));
    assert_eq!(
        ranged("absent_over_time(temperature[1m])", 0, 180, 60),
        Vec::<String>::new()
    );
    assert_eq!(
        ranged(
            "absent_over_time({__name__=~\"gone|resets_total\"}[1m])",
            240,
            420,
            60
        ),
        ["{} 300:1 360:1 420:1"]
    );
    assert_eq!(
        ranged(
            "absent_over_time({__name__=~\"gone|odd\"}[30s])",
            0,
            120,
            60
        ),
        ["{} 120:1"]
    );
    assert_eq!(
        ranged("absent_over_time({__name__=~\"gone|odd\"}[30s])", 0, 60, 60),
        Vec::<String>::new()
    );
}

#[test]
fn subqueries_answer_at_steps_of_their_own() {
    assert_eq!(
        at("max_over_time(temperature{room=\"hall\"}[3m:1m])", 180),
        ["{room=\"hall\"} 19.5"]
    );
    assert_eq!(
        at("max_over_time(temperature{room=\"hall\"}[3m:])", 180),
        ["{room=\"hall\"} 19.5"]
    );
    assert_eq!(
        at(
            "min_over_time(temperature{room=\"hall\"}[2m:1m] offset 1m)",
            180
        ),
        ["{room=\"hall\"} 17"]
    );
    assert_eq!(
        at("min_over_time(temperature{room=\"hall\"}[2m:1m] @ 60)", 600),
        ["{room=\"hall\"} 17"]
    );
    assert_eq!(
        at("temperature{room=\"hall\"}[2m:1m]", 180),
        ["{__name__=\"temperature\", room=\"hall\"} 120:19 180:19.5"]
    );
    assert_eq!(
        at("temperature{room=\"hall\"}[90s:1m]", 150),
        ["{__name__=\"temperature\", room=\"hall\"} 120:19"]
    );
    assert_eq!(
        at("temperature{room=\"hall\"}[100s:1m]", 150),
        ["{__name__=\"temperature\", room=\"hall\"} 60:17 120:19"]
    );
    assert_eq!(
        at(
            "sum_over_time(rate(requests_total{instance=\"b\"}[2m])[4m:2m])",
            600
        ),
        ["{instance=\"b\", job=\"api\"} 0.6666666666666666"]
    );
    assert_eq!(
        at(
            "max_over_time((temperature{room=\"hall\"} @ 0)[2m:1m] @ 120)",
            600
        ),
        ["{room=\"hall\"} 18"]
    );
    assert_eq!(
        ranged(
            "max_over_time(temperature{room=\"hall\"}[1m:1m])",
            60,
            120,
            60
        ),
        ["{room=\"hall\"} 60:17 120:19"]
    );
    assert_eq!(
        at("max_over_time(temperature{room=\"hall\"}[5m:1m])", 90),
        ["{room=\"hall\"} 18"]
    );
}
