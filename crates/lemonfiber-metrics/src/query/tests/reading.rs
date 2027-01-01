//! What a query reads and how it is refused: parsing, selectors and the operators.

use super::*;

#[test]
fn faults_and_answers_carry_prometheus_names() {
    assert_eq!(
        [Fault::BadData, Fault::Execution, Fault::Timeout].map(Fault::name),
        ["bad_data", "execution", "timeout"]
    );
    let kinds: Vec<&str> = ["1", "\"text\"", "requests_total", "requests_total[1m]"]
        .iter()
        .filter_map(|query| answered(query, 60).ok())
        .map(|answer| answer.kind())
        .collect();
    assert_eq!(kinds, ["scalar", "string", "vector", "matrix"]);
}

#[test]
fn values_are_written_as_prometheus_writes_them() {
    let written: Vec<String> = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.25, 1e21, -0.0]
        .map(formatted)
        .to_vec();
    assert_eq!(
        written,
        [
            "NaN",
            "+Inf",
            "-Inf",
            "0.25",
            "1000000000000000000000",
            "-0"
        ]
    );
    let exponent: Vec<String> = [1e6, 123_456.0, 1e-5, 0.0001, -2.5e-7, 0.0, f64::NAN]
        .map(go_format_v)
        .to_vec();
    assert_eq!(
        exponent,
        ["1e+06", "123456", "1e-05", "0.0001", "-2.5e-07", "0", "NaN"]
    );
    assert_eq!(go_search(10, |index| index >= 7), 7);
    assert_eq!(go_search(0, |_| true), 0);
    assert_eq!(
        go_quote("a\"b\\c\nd\te\rf\u{7}\u{8}\u{c}\u{b}\u{1}é"),
        "\"a\\\"b\\\\c\\nd\\te\\rf\\a\\b\\f\\v\\x01é\""
    );
}

#[test]
fn go_float_rules_are_kept() {
    use crate::query::value::{go_compare, go_int64, go_max, go_min, kahan_inc};
    use std::cmp::Ordering;
    assert!(go_max(f64::NAN, 1.0).is_nan());
    assert!(go_min(1.0, f64::NAN).is_nan());
    assert!(go_max(-0.0, 0.0).is_sign_positive());
    assert!(go_max(0.0, -0.0).is_sign_positive());
    assert!(go_min(0.0, -0.0).is_sign_negative());
    assert!(go_min(-0.0, 0.0).is_sign_negative());
    assert_eq!((go_max(1.0, 2.0), go_max(2.0, 1.0)), (2.0, 2.0));
    assert_eq!((go_min(1.0, 2.0), go_min(2.0, 1.0)), (1.0, 1.0));
    assert_eq!(
        [
            (f64::NAN, f64::NAN),
            (f64::NAN, 1.0),
            (1.0, f64::NAN),
            (1.0, 2.0)
        ]
        .map(|(a, b)| go_compare(a, b)),
        [
            Ordering::Equal,
            Ordering::Less,
            Ordering::Greater,
            Ordering::Less
        ]
    );
    assert_eq!(
        [f64::NAN, 1e19, -1e19, -2.7].map(go_int64),
        [i64::MIN, i64::MIN, i64::MIN, -2]
    );
    assert_eq!(kahan_inc(f64::INFINITY, 1.0, 0.5), (f64::INFINITY, 0.0));
    assert_eq!(kahan_inc(1e-20, 1.0, 0.0), (1.0, 1e-20));
    assert_eq!(kahan_inc(1.0, 1e-20, 0.0), (1.0, 1e-20));
}

#[test]
fn near_equality_holds_stale_markers_apart() {
    let stale = f64::from_bits(STALE);
    assert!(almost_equal(stale, stale, 1e-12));
    assert!(!almost_equal(stale, f64::NAN, 1e-12));
    assert!(almost_equal(f64::NAN, f64::NAN, 1e-12));
    assert!(almost_equal(1.0, 1.0 + 1e-15, 1e-12));
    assert!(!almost_equal(0.0, 1e-300, 1e-12));
    assert!(!almost_equal(1.0, 2.0, 1e-12));
}

#[test]
fn a_range_holding_nothing_but_a_stale_marker_reads_as_no_series() {
    assert!(at("gone[1m]", 90).is_empty());
}

#[test]
fn a_query_that_is_not_promql_is_refused_with_the_parsers_reason() {
    let refusal = refused("requests_total{");
    assert_eq!(refusal.fault, Fault::BadData);
    assert!(refusal.message.starts_with("invalid parameter \"query\": "));
}

#[test]
fn what_promql_parser_cannot_read_is_named() {
    let cases = [
        (
            "info(info, {version=~\".*\"})",
            "info is not evaluated: Prometheus evaluates it only with promql-experimental-functions",
        ),
        (
            "requests_total smoothed",
            "the smoothed modifier is not evaluated",
        ),
        (
            "requests_total[1m] anchored",
            "the anchored modifier is not evaluated",
        ),
        (
            "rate(requests_total[5m * 2])",
            "duration expressions are not evaluated",
        ),
        (
            "requests_total offset STEP()",
            "duration expressions are not evaluated",
        ),
        (
            "requests_total bitand 4",
            "the bitand operator is not evaluated",
        ),
        (
            "latency </ 0.5",
            "the </ operator is not evaluated: it reads native histograms, which the store does not hold",
        ),
        (
            "latency >/ on() vector(1)",
            "the >/ operator is not evaluated: it reads native histograms, which the store does not hold",
        ),
        (
            "http.requests",
            "a name with a dot or a letter outside ASCII is read only quoted, as {\"http.requests\"}",
        ),
        (
            "温度",
            "a name with a dot or a letter outside ASCII is read only quoted, as {\"http.requests\"}",
        ),
    ];
    for (query, reason) in cases {
        assert_eq!(
            refused(query).message,
            format!("invalid parameter \"query\": {reason}"),
            "{query}"
        );
    }
    let commented = refused("requests_total{ # a.b bitand </ 温度\n").message;
    assert!(!commented.contains("not evaluated"), "{commented}");
    assert!(!commented.contains("quoted"), "{commented}");
}

#[test]
fn what_the_store_does_not_evaluate_is_refused() {
    let cases = [
        (
            "histogram_count(latency_bucket)",
            "histogram_count is not evaluated: it reads native histograms, which the store does not hold",
        ),
        (
            "sum(limitk(2, requests_total))",
            "limitk is not evaluated: Prometheus evaluates it only with promql-experimental-functions",
        ),
        (
            "1 + abs(-sort_by_label(requests_total))",
            "sort_by_label is not evaluated: Prometheus evaluates it only with promql-experimental-functions",
        ),
        (
            "topk(scalar(mad_over_time(requests_total[1m])), requests_total)",
            "mad_over_time is not evaluated: Prometheus evaluates it only with promql-experimental-functions",
        ),
        (
            "(max_over_time(ts_of_max_over_time(requests_total[1m])[5m:]))",
            "ts_of_max_over_time is not evaluated: Prometheus evaluates it only with promql-experimental-functions",
        ),
        (
            "requests_total{job=\"api\" or job=\"web\"}",
            "\"or\" between label matchers is not PromQL",
        ),
        (
            "rate(requests_total{job=\"api\" or job=\"web\"}[1m])",
            "\"or\" between label matchers is not PromQL",
        ),
        (
            "requests_total + fill(0) requests_total",
            "fill modifiers are not evaluated: Prometheus evaluates them only with promql-binop-fill-modifiers",
        ),
    ];
    for (query, reason) in cases {
        assert_eq!(
            refused(query).message,
            format!("invalid parameter \"query\": {reason}"),
            "{query}"
        );
    }
}

#[derive(Debug)]
struct Foreign;

impl ExtensionExpr for Foreign {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn name(&self) -> &'static str {
        "foreign"
    }

    fn value_type(&self) -> ValueType {
        ValueType::Vector
    }

    fn children(&self) -> &[Expr] {
        &[]
    }

    fn with_new_children(&self, _: Vec<Expr>) -> Arc<dyn ExtensionExpr> {
        Arc::new(Self)
    }
}

#[test]
fn an_extension_expression_is_neither_read_nor_evaluated() {
    let foreign = Expr::Extension(Extension {
        expr: Arc::new(Foreign),
    });
    assert_eq!(
        crate::query::refusal(&foreign).as_deref(),
        Some("extension expressions are not evaluated")
    );
    let memory = store();
    let run = run(&memory, 100, Instant::now() + Duration::from_secs(60));
    let evaluator = Evaluator {
        run: &run,
        start: 0,
        end: 0,
        interval: 1,
    };
    assert_eq!(
        evaluator
            .eval(&foreign)
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some("extension expressions are not evaluated")
    );
    assert!(crate::query::reach::windows(&foreign, 0, 0).is_empty());
}

#[test]
fn a_range_query_is_held_to_prometheus_bounds() {
    assert_eq!(
        ranged("1", 60, 0, 1),
        ["invalid parameter \"end\": end timestamp must not be before start time"]
    );
    assert_eq!(
        ranged("1", 0, 60, 0),
        [
            "invalid parameter \"step\": zero or negative query resolution step widths are not accepted. Try a positive integer"
        ]
    );
    assert_eq!(
        ranged("1", 0, 11_001, 1),
        [
            "exceeded maximum resolution of 11,000 points per timeseries. Try decreasing the query resolution (?step=XX)"
        ]
    );
    assert_eq!(
        ranged("requests_total[1m]", 0, 60, 30),
        [
            "invalid parameter \"query\": invalid expression type \"range vector\" for range query, must be Scalar or instant Vector"
        ]
    );
    assert_eq!(
        ranged("\"text\"", 0, 60, 30),
        [
            "invalid parameter \"query\": invalid expression type \"string\" for range query, must be Scalar or instant Vector"
        ]
    );
    assert!(crate::query::matrix(Value::Text(String::new())).is_empty());
}

#[test]
fn a_range_query_answers_each_series_in_label_order() {
    assert_eq!(
        ranged("requests_total{instance=\"a\"}", 60, 180, 60),
        [
            "{__name__=\"requests_total\", instance=\"a\", job=\"api\"} 60:10 120:20 180:30",
            "{__name__=\"requests_total\", instance=\"a\", job=\"web\"} 60:30 120:60 180:90",
        ]
    );
    assert_eq!(ranged("time()", 0, 120, 60), ["{} 0:0 60:60 120:120"]);
}

#[test]
fn an_instant_selector_reads_the_latest_sample_within_the_lookback() {
    assert_eq!(
        at("temperature{room=\"kitchen\"}", 150),
        ["{__name__=\"temperature\", room=\"kitchen\"} 21"]
    );
    assert!(at("temperature", 480).is_empty());
    assert_eq!(at("temperature", 479).len(), 2);
    assert!(at("gone", 90).is_empty());
    assert_eq!(at("gone", 30), ["{__name__=\"gone\"} 1"]);
    assert_eq!(at("odd", 0), ["{__name__=\"odd\"} NaN"]);
    assert_eq!(
        at("{__name__=\"temperature\", room!=\"hall\"}", 0),
        ["{__name__=\"temperature\", room=\"kitchen\"} 20"]
    );
    assert_eq!(
        at("temperature{room=~\"ha.*\"}", 0),
        ["{__name__=\"temperature\", room=\"hall\"} 18"]
    );
    assert_eq!(
        at("temperature{room!~\"ha.*\"}", 0),
        ["{__name__=\"temperature\", room=\"kitchen\"} 20"]
    );
}

#[test]
fn offsets_and_at_modifiers_move_where_a_selector_reads() {
    assert_eq!(
        at("temperature{room=\"hall\"} offset 1m", 120),
        ["{__name__=\"temperature\", room=\"hall\"} 17"]
    );
    assert_eq!(
        at("temperature{room=\"hall\"} offset -1m", 60),
        ["{__name__=\"temperature\", room=\"hall\"} 19"]
    );
    assert_eq!(
        at("temperature{room=\"hall\"} @ 60", 600),
        ["{__name__=\"temperature\", room=\"hall\"} 17"]
    );
    assert!(at("temperature{room=\"hall\"} @ -60", 0).is_empty());
    assert_eq!(
        ranged("temperature{room=\"hall\"} @ start()", 60, 120, 60),
        ["{__name__=\"temperature\", room=\"hall\"} 60:17 120:17"]
    );
    assert_eq!(
        ranged("temperature{room=\"hall\"} @ end()", 60, 120, 60),
        ["{__name__=\"temperature\", room=\"hall\"} 60:19 120:19"]
    );
}

#[test]
fn a_range_selector_answers_the_samples_after_its_start() {
    assert_eq!(
        at("temperature{room=\"hall\"}[2m]", 180),
        ["{__name__=\"temperature\", room=\"hall\"} 120:19 180:19.5"]
    );
    assert_eq!(at("gone[5m]", 90), ["{__name__=\"gone\"} 0:1"]);
    assert!(at("gone[1m]", 600).is_empty());
}

#[test]
fn literals_and_parentheses_answer_themselves() {
    assert_eq!(at("(\"text\")", 0), ["text"]);
    assert_eq!(at("((1))", 0), ["1"]);
    assert_eq!(
        at("-temperature{room=\"hall\"}", 0),
        ["{room=\"hall\"} -18"]
    );
    assert_eq!(at("-typed", 0), ["{job=\"t\"} -4"]);
    assert_eq!(at("-temperature", 0).len(), 2);
    assert_eq!(
        at("-{__name__=~\"gone|odd\"}", 0),
        ["vector cannot contain metrics with the same labelset"]
    );
}

#[test]
fn binary_operators_between_scalars() {
    let cases = [
        ("1 + 2", "3"),
        ("5 - 7", "-2"),
        ("3 * 4", "12"),
        ("1 / 0", "+Inf"),
        ("2 ^ 10", "1024"),
        ("-7 % 3", "-1"),
        ("1 atan2 1", "0.7853981633974483"),
        ("1 == bool 1", "1"),
        ("1 != bool 1", "0"),
        ("2 > bool 1", "1"),
        ("2 < bool 1", "0"),
        ("2 >= bool 2", "1"),
        ("3 <= bool 2", "0"),
        ("1 == bool 2", "0"),
    ];
    for (query, expected) in cases {
        assert_eq!(at(query, 0), [expected], "{query}");
    }
}

#[test]
fn binary_operators_between_a_vector_and_a_scalar() {
    assert_eq!(
        at("temperature{room=\"hall\"} * 2", 0),
        ["{room=\"hall\"} 36"]
    );
    assert_eq!(
        at("2 * temperature{room=\"hall\"}", 0),
        ["{room=\"hall\"} 36"]
    );
    assert_eq!(
        at("temperature > 19", 0),
        ["{__name__=\"temperature\", room=\"kitchen\"} 20"]
    );
    assert_eq!(
        at("19 < temperature", 0),
        ["{__name__=\"temperature\", room=\"kitchen\"} 20"]
    );
    assert_eq!(
        sorted_at("temperature > bool 19", 0),
        ["{room=\"hall\"} 0", "{room=\"kitchen\"} 1"]
    );
    assert_eq!(
        sorted_at("19 < bool temperature", 0),
        ["{room=\"hall\"} 0", "{room=\"kitchen\"} 1"]
    );
}

#[test]
fn vectors_match_one_to_one_on_their_labels() {
    assert_eq!(
        sorted_at("requests_total - requests_total", 60),
        [
            "{instance=\"a\", job=\"api\"} 0",
            "{instance=\"a\", job=\"web\"} 0",
            "{instance=\"b\", job=\"api\"} 0"
        ]
    );
    assert_eq!(
        at(
            "requests_total{instance=\"b\"} / on(job) requests_total{instance=\"a\", job=\"api\"}",
            60
        ),
        ["{job=\"api\"} 2"]
    );
    assert_eq!(
        at(
            "requests_total{instance=\"b\"} > ignoring(instance) requests_total{instance=\"a\"}",
            60
        ),
        ["{__name__=\"requests_total\", job=\"api\"} 20"]
    );
    assert_eq!(
        at(
            "requests_total{instance=\"b\"} < bool ignoring(instance) requests_total{instance=\"a\"}",
            60
        ),
        ["{job=\"api\"} 0"]
    );
    assert!(at("requests_total + temperature", 60).is_empty());
    assert!(at("requests_total + nothing", 60).is_empty());
    assert_eq!(
        at("requests_total{job=\"api\"} + on(job) group_right info", 60),
        [
            "found duplicate series for the match group {job=\"api\"} on the left hand-side of the operation: [{__name__=\"requests_total\", instance=\"a\", job=\"api\"}, {__name__=\"requests_total\", instance=\"b\", job=\"api\"}];many-to-many matching not allowed: matching labels must be unique on one side"
        ]
    );
    assert_eq!(
        at("info + on(job) requests_total{job=\"api\"}", 60),
        [
            "found duplicate series for the match group {job=\"api\"} on the right hand-side of the operation: [{__name__=\"requests_total\", instance=\"a\", job=\"api\"}, {__name__=\"requests_total\", instance=\"b\", job=\"api\"}];many-to-many matching not allowed: matching labels must be unique on one side"
        ]
    );
    assert_eq!(
        at(
            "info + ignoring(instance, version) requests_total{job=\"api\"}",
            60
        ),
        [
            "found duplicate series for the match group {job=\"api\"} on the right hand-side of the operation: [{__name__=\"requests_total\", instance=\"a\", job=\"api\"}, {__name__=\"requests_total\", instance=\"b\", job=\"api\"}];many-to-many matching not allowed: matching labels must be unique on one side"
        ]
    );
    assert_eq!(
        at("requests_total{job=\"api\"} + on(job) info", 60),
        [
            "multiple matches for labels: many-to-one matching must be explicit (group_left/group_right)"
        ]
    );
}

#[test]
fn vectors_match_many_to_one_with_group_modifiers() {
    assert_eq!(
        sorted_at(
            "requests_total{job=\"api\"} * on(job) group_left(version) info",
            60
        ),
        [
            "{instance=\"a\", job=\"api\", version=\"1.2\"} 10",
            "{instance=\"b\", job=\"api\", version=\"1.2\"} 20"
        ]
    );
    assert_eq!(
        sorted_at(
            "info * on(job) group_right(version) requests_total{job=\"api\"}",
            60
        ),
        [
            "{instance=\"a\", job=\"api\", version=\"1.2\"} 10",
            "{instance=\"b\", job=\"api\", version=\"1.2\"} 20"
        ]
    );
    assert_eq!(
        sorted_at("requests_total + on(job) group_left info", 60),
        [
            "{instance=\"a\", job=\"api\"} 11",
            "{instance=\"b\", job=\"api\"} 21"
        ]
    );
    assert_eq!(
        sorted_at(
            "requests_total{job=\"api\"} == on(job) group_left(nope) info",
            60
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        sorted_at(
            "requests_total{job=\"api\"} > bool on(job) group_left info",
            60
        ),
        [
            "{instance=\"a\", job=\"api\"} 1",
            "{instance=\"b\", job=\"api\"} 1"
        ]
    );
    assert_eq!(
        at(
            "requests_total{job=\"api\"} * on(job) group_left(instance) label_replace(info, \"instance\", \"z\", \"\", \"\")",
            60
        ),
        ["multiple matches for labels: grouping labels must ensure unique matches"]
    );
}

#[test]
fn set_operators_keep_or_drop_whole_series() {
    assert_eq!(
        sorted_at("temperature and temperature{room=\"hall\"}", 0),
        ["{__name__=\"temperature\", room=\"hall\"} 18"]
    );
    assert!(at("temperature and nothing", 0).is_empty());
    assert_eq!(at("temperature{room=\"hall\"} or temperature", 0).len(), 2);
    assert_eq!(
        sorted_at("temperature unless temperature{room=\"hall\"}", 0),
        ["{__name__=\"temperature\", room=\"kitchen\"} 20"]
    );
    assert_eq!(at("temperature unless nothing", 0).len(), 2);
    assert_eq!(at("temperature and on() info", 0).len(), 2);
}
