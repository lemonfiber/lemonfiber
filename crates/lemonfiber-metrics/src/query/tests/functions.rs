//! Functions over each sample: arithmetic, sorting, dates, quantiles and labels.

use super::*;

#[test]
fn per_sample_functions_map_each_value() {
    let cases = [
        ("abs(-temperature{room=\"hall\"})", 17.0),
        ("ceil(temperature{room=\"hall\"} / 4)", 5.0),
        ("floor(temperature{room=\"hall\"} / 4)", 4.0),
        ("exp(vector(0))", 1.0),
        ("sqrt(vector(16))", 4.0),
        ("ln(vector(1))", 0.0),
        ("log2(vector(8))", 3.0),
        ("log10(vector(1000))", 3.0),
        ("sin(vector(0))", 0.0),
        ("cos(vector(0))", 1.0),
        ("tan(vector(0))", 0.0),
        ("asin(vector(0))", 0.0),
        ("acos(vector(1))", 0.0),
        ("atan(vector(0))", 0.0),
        ("sinh(vector(0))", 0.0),
        ("cosh(vector(0))", 1.0),
        ("tanh(vector(0))", 0.0),
        ("asinh(vector(0))", 0.0),
        ("acosh(vector(1))", 0.0),
        ("atanh(vector(0))", 0.0),
        ("rad(vector(180))", std::f64::consts::PI),
        ("deg(vector(pi()))", 180.0),
        ("sgn(vector(-3))", -1.0),
        ("sgn(vector(3))", 1.0),
        ("sgn(vector(0))", 0.0),
        ("round(vector(2.5))", 3.0),
        ("round(vector(2.26), 0.1)", 2.3),
        ("clamp(vector(5), 0, 3)", 3.0),
        ("clamp_min(vector(-5), 0)", 0.0),
        ("clamp_max(vector(5), 3)", 3.0),
        ("scalar(temperature{room=\"hall\"})", 17.0),
        ("time()", 60.0),
        ("pi()", std::f64::consts::PI),
        ("timestamp(temperature{room=\"hall\"})", 60.0),
        ("timestamp((temperature{room=\"hall\"}))", 60.0),
        ("timestamp(temperature{room=\"hall\"} offset 1m)", 0.0),
        ("timestamp(-temperature{room=\"hall\"})", 70.0),
    ];
    for (query, expected) in cases {
        close(
            query,
            if query.contains("-temperature") && query.starts_with("timestamp") {
                70
            } else {
                60
            },
            expected,
        );
    }
    assert!(at("clamp(vector(5), 3, 0)", 0).is_empty());
    assert_eq!(at("scalar(temperature)", 0), ["NaN"]);
    assert_eq!(at("timestamp(temperature)", 0).len(), 2);
    assert_eq!(at("start_timestamp(temperature)", 0), Vec::<String>::new());
}

#[test]
fn sort_orders_values_with_nan_last() {
    let unsorted = "temperature or odd";
    let values = |query: String| -> Vec<String> {
        at(&query, 0)
            .iter()
            .filter_map(|line| line.rsplit(' ').next().map(str::to_owned))
            .collect()
    };
    assert_eq!(values(format!("sort({unsorted})")), ["18", "20", "NaN"]);
    assert_eq!(
        values(format!("sort_desc({unsorted})")),
        ["20", "18", "NaN"]
    );
    assert_eq!(
        values(format!("sort(odd or {unsorted})")),
        ["18", "20", "NaN"]
    );
    assert_eq!(
        values(
            "sort_desc(odd or (temperature + 0) or label_replace(odd, \"copy\", \"1\", \"\", \"\"))"
                .to_owned()
        ),
        ["20", "18", "NaN", "NaN"]
    );
}

#[test]
fn date_functions_read_utc_dates() {
    let cases = [
        ("year(vector(1700000000))", 2023.0),
        ("month(vector(1700000000))", 11.0),
        ("day_of_month(vector(1700000000))", 14.0),
        ("day_of_week(vector(1700000000))", 2.0),
        ("day_of_year(vector(1700000000))", 318.0),
        ("hour(vector(1700000000))", 22.0),
        ("minute(vector(1700000000))", 13.0),
        ("days_in_month(vector(1700000000))", 30.0),
        ("days_in_month(vector(1702944000))", 31.0),
        ("days_in_month(vector(1709251200 - 86400))", 29.0),
        ("year()", 1970.0),
        ("year(vector(-1))", 1969.0),
        ("month(vector(951782400))", 2.0),
    ];
    for (query, expected) in cases {
        close(query, 0, expected);
    }
    let civil = Civil::at(0);
    assert_eq!(
        crate::query::calendar::part("hour").map(|part| part(&civil)),
        Some(0.0)
    );
}

#[test]
fn histogram_quantile_reads_classic_buckets() {
    close("histogram_quantile(0.5, latency_bucket)", 0, 0.4);
    close("histogram_quantile(0.1, latency_bucket)", 0, 0.05);
    close("histogram_quantile(0.9, latency_bucket)", 0, 1.0);
    close("histogram_quantile(0.75, latency_bucket)", 0, 0.875);
    assert_eq!(at("histogram_quantile(-1, latency_bucket)", 0), ["{} -Inf"]);
    assert_eq!(at("histogram_quantile(2, latency_bucket)", 0), ["{} +Inf"]);
    assert_eq!(
        at("histogram_quantile(scalar(odd), latency_bucket)", 0),
        ["{} NaN"]
    );
    assert_eq!(
        at("histogram_quantile(0.5, latency_bucket{le!=\"+Inf\"})", 0),
        ["{} NaN"]
    );
    assert_eq!(
        at("histogram_quantile(0.5, latency_bucket * 0)", 0),
        ["{} NaN"]
    );
    assert!(at("histogram_quantile(0.5, temperature)", 0).is_empty());
    assert_eq!(
        at("histogram_quantile(0.5, latency_bucket{le=\"+Inf\"})", 0),
        ["{} NaN"]
    );
    let skewed = Memory(vec![
        stored(&[("__name__", "h_bucket"), ("le", "-1")], &[(0, 2.0)]),
        stored(&[("__name__", "h_bucket"), ("le", "0.5")], &[(0, 1.0)]),
        stored(&[("__name__", "h_bucket"), ("le", "1")], &[(0, 1.0)]),
        stored(&[("__name__", "h_bucket"), ("le", "1.0")], &[(0, 1.0)]),
        stored(&[("__name__", "h_bucket"), ("le", "2")], &[(0, 3.0)]),
        stored(
            &[("__name__", "h_bucket"), ("le", "3")],
            &[(0, 3.0 + 1e-13)],
        ),
        stored(&[("__name__", "h_bucket"), ("le", "+Inf")], &[(0, 4.0)]),
    ]);
    let value = |query: &str| {
        Query::parse(query)
            .and_then(|parsed| parsed.instant(&skewed, 0))
            .map(|answer| shown(&answer))
            .unwrap_or_default()
    };
    assert_eq!(value("histogram_quantile(0.25, h_bucket)"), ["{} -1"]);
    assert_eq!(value("histogram_quantile(0.6, h_bucket)"), ["{} 1.4"]);
    assert_eq!(value("histogram_quantile(0.75, h_bucket)"), ["{} 2"]);
    assert_eq!(value("histogram_quantile(0.9, h_bucket)"), ["{} 3"]);
}

#[test]
fn quantiles_interpolate_between_ranks() {
    let mut empty: Vec<f64> = Vec::new();
    assert!(crate::query::quantile::quantile(0.5, &mut empty).is_nan());
    let quantile =
        |q: f64, values: &[f64]| crate::query::quantile::quantile(q, &mut values.to_vec());
    assert!(quantile(f64::NAN, &[1.0]).is_nan());
    assert_eq!(
        [
            quantile(-0.5, &[1.0]),
            quantile(1.5, &[1.0]),
            quantile(0.5, &[3.0, 1.0, 2.0]),
            quantile(0.25, &[1.0, 2.0]),
            quantile(0.5, &[f64::INFINITY, f64::INFINITY]),
        ]
        .map(f64::to_bits),
        [f64::NEG_INFINITY, f64::INFINITY, 2.0, 1.25, f64::INFINITY].map(f64::to_bits)
    );
    assert_eq!(at("quantile(0.5, odd or temperature)", 0), ["{} 18"]);
}

#[test]
fn label_replace_and_label_join_rewrite_labels() {
    assert_eq!(
        at(
            "label_replace(temperature{room=\"hall\"}, \"floor\", \"$1-up\", \"room\", \"(h).*\")",
            0
        ),
        ["{__name__=\"temperature\", floor=\"h-up\", room=\"hall\"} 18"]
    );
    assert_eq!(
        at(
            "label_replace(temperature{room=\"hall\"}, \"room\", \"\", \"room\", \".*\")",
            0
        ),
        ["{__name__=\"temperature\"} 18"]
    );
    assert_eq!(
        at(
            "label_replace(temperature{room=\"hall\"}, \"room\", \"x\", \"room\", \"nope\")",
            0
        ),
        ["{__name__=\"temperature\", room=\"hall\"} 18"]
    );
    assert_eq!(
        at(
            "label_replace(temperature, \"room\", \"x\", \"room\", \".*\")",
            0
        ),
        ["vector cannot contain metrics with the same labelset"]
    );
    assert_eq!(
        at(
            "label_replace(temperature, \"room\", \"x\", \"room\", \"(\")",
            0
        ),
        ["invalid regular expression in label_replace(): ("]
    );
    assert_eq!(
        at(
            "label_replace(temperature, \"\", \"x\", \"room\", \".*\")",
            0
        ),
        ["invalid destination label name in label_replace(): "]
    );
    assert_eq!(
        at(
            "label_join(temperature{room=\"hall\"}, \"both\", \"-\", \"__name__\", \"room\")",
            0
        ),
        ["{__name__=\"temperature\", both=\"temperature-hall\", room=\"hall\"} 18"]
    );
    assert_eq!(
        at(
            "label_join(temperature{room=\"hall\"}, \"room\", \"-\", \"nope\")",
            0
        ),
        ["{__name__=\"temperature\"} 18"]
    );
    assert_eq!(
        at("label_join(temperature, \"x\", \"-\", \"\")", 0),
        ["invalid source label name in label_join(): "]
    );
    assert_eq!(
        at("label_join(temperature, \"\", \"-\", \"room\")", 0),
        ["invalid destination label name in label_join(): "]
    );
}

#[test]
fn a_string_argument_is_read_through_its_parentheses_and_anything_else_is_no_text() {
    assert_eq!(
        at(
            "label_replace(temperature{room=\"hall\"}, (\"floor\"), ((\"$1-up\")), (\"room\"), (\"(h).*\"))",
            0
        ),
        ["{__name__=\"temperature\", floor=\"h-up\", room=\"hall\"} 18"]
    );
    assert_eq!(
        at(
            "label_join(temperature{room=\"hall\"}, (\"both\"), (\"-\"), (\"__name__\"), (\"room\"))",
            0
        ),
        ["{__name__=\"temperature\", both=\"temperature-hall\", room=\"hall\"} 18"]
    );
    assert_eq!(
        crate::query::functions::text(&parsed("(\"floor\")")),
        "floor"
    );
    assert_eq!(crate::query::functions::text(&parsed("1")), "");
}

#[test]
fn a_function_the_evaluator_does_not_know_is_refused_naming_it() {
    let refused = crate::query::functions::per_step("nonesuch", &[])
        .err()
        .map(|refused| refused.message);
    assert_eq!(
        refused.as_deref(),
        Some("function \"nonesuch\" is not evaluated")
    );
}
