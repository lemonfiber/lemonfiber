use super::*;
use crate::day::Point;
use crate::query::{Sampled, Stored};

struct Two;

impl Source for Two {
    fn select(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
        _most: usize,
    ) -> Option<Vec<Stored>> {
        let labels: Labels = [("__name__".to_owned(), "up".to_owned())].into();
        let points = [0, 60_000]
            .into_iter()
            .filter(|at_ms| (from_ms..=to_ms).contains(at_ms))
            .map(|at_ms| Point { at_ms, value: 1.0 })
            .collect();
        Some(
            wanted(&labels)
                .then_some(Stored { labels, points })
                .into_iter()
                .collect(),
        )
    }
}

fn message(answer: Result<Answer, Refused>) -> String {
    answer.map_or_else(|refused| refused.message, |answer| answered(&answer))
}

#[test]
fn each_fault_is_answered_with_prometheus_status() {
    assert_eq!(
        [Fault::BadData, Fault::Execution, Fault::Timeout].map(status),
        [400, 422, 503]
    );
}

#[test]
fn an_instant_query_reads_its_time_or_takes_now() {
    let answer = |time| message(instant(&Two, Some("up"), time, 60_000));
    let at_sixty = "{\"status\":\"success\",\"data\":{\"resultType\":\"vector\",\"result\":[{\"metric\":{\"__name__\":\"up\"},\"value\":[60,\"1\"]}]}}";
    assert_eq!(answer(None), at_sixty);
    assert_eq!(answer(Some("")), at_sixty);
    assert_eq!(answer(Some("60")), at_sixty);
    assert_eq!(answer(Some("1970-01-01T00:01:00Z")), at_sixty);
    assert_eq!(
        answer(Some("soon")),
        "invalid parameter \"time\": cannot parse \"soon\" to a valid timestamp"
    );
    assert!(message(instant(&Two, None, None, 0)).starts_with("invalid parameter \"query\": "));
}

#[test]
fn a_range_query_reads_its_parameters_in_prometheus_order() {
    let answer = |start, end, step| message(range(&Two, Some("up"), start, end, step));
    assert_eq!(
        answer(Some("0"), Some("60"), Some("1m")),
        "{\"status\":\"success\",\"data\":{\"resultType\":\"matrix\",\"result\":[{\"metric\":{\"__name__\":\"up\"},\"values\":[[0,\"1\"],[60,\"1\"]]}]}}"
    );
    assert_eq!(
        answer(None, Some("x"), None),
        "invalid parameter \"start\": cannot parse \"\" to a valid timestamp"
    );
    assert_eq!(
        answer(Some("0"), None, None),
        "invalid parameter \"end\": cannot parse \"\" to a valid timestamp"
    );
    assert_eq!(
        answer(Some("60"), Some("0"), Some("x")),
        "invalid parameter \"end\": end timestamp must not be before start time"
    );
    assert_eq!(
        answer(Some("0"), Some("60"), None),
        "invalid parameter \"step\": cannot parse \"\" to a valid duration"
    );
    assert_eq!(
        answer(Some("0"), Some("60"), Some("0")),
        "invalid parameter \"step\": zero or negative query resolution step widths are not accepted. Try a positive integer"
    );
    assert_eq!(
        answer(Some("0"), Some("100000"), Some("1s")),
        "exceeded maximum resolution of 11,000 points per timeseries. Try decreasing the query resolution (?step=XX)"
    );
    assert!(
        message(range(&Two, None, Some("0"), Some("60"), Some("1m")))
            .starts_with("invalid parameter \"query\": ")
    );
}

#[test]
fn seconds_are_read_to_the_millisecond_as_prometheus_rounds_them() {
    assert_eq!(timestamp("1.5"), Ok(1500));
    assert_eq!(timestamp("-1.5"), Ok(-1500));
    assert_eq!(timestamp("0.0005"), Ok(1));
    assert_eq!(timestamp("1435781451.781"), Ok(1_435_781_451_781));
    for text in ["1e20", "NaN", "inf"] {
        assert_eq!(
            timestamp(text),
            Err(format!("cannot parse \"{text}\" to a valid timestamp"))
        );
    }
}

#[test]
fn rfc3339_times_are_read_as_go_reads_them() {
    let cases = [
        ("2015-07-01T20:10:51.781Z", Some(1_435_781_451_781)),
        ("2015-07-01T20:10:51Z", Some(1_435_781_451_000)),
        ("2015-07-01T22:10:51.781+02:00", Some(1_435_781_451_781)),
        ("2015-07-01T18:40:51.781-01:30", Some(1_435_781_451_781)),
        ("2015-07-01T20:10:51.7819999999Z", Some(1_435_781_451_781)),
        ("2024-02-29T00:00:00Z", Some(1_709_164_800_000)),
        ("1969-12-31T23:59:59Z", Some(-1000)),
        ("2000-03-01T00:00:00Z", Some(951_868_800_000)),
        ("2023-02-29T00:00:00Z", None),
        ("2100-02-29T00:00:00Z", None),
        ("2023-04-31T00:00:00Z", None),
        ("2015-07-01 20:10:51Z", None),
        ("2015-07-01T24:10:51Z", None),
        ("2015-07-01T20:10:51.Z", None),
        ("2015-07-01T20:10:51+0200", None),
        ("2015-07-01T20:10:51x02:00", None),
        ("2015-07-01T20:10:51+02-00", None),
        ("2015-07-01T20:10:51+24:00", None),
        ("2015-07-01T20:10", None),
        ("2015-07-0éT20:10:51Z", None),
    ];
    for (text, expected) in cases {
        assert_eq!(rfc3339(text), expected, "{text}");
    }
}

#[test]
fn durations_are_read_as_seconds_or_in_units_biggest_first() {
    let second = 1_000_000_000;
    assert_eq!(duration("1.5"), Ok(second + second / 2));
    assert_eq!(duration("-1"), Ok(-second));
    assert_eq!(duration("0"), Ok(0));
    assert_eq!(duration("1h30m"), Ok(5_400 * second));
    assert_eq!(duration("1y1w1d1h1m1s1ms"), Ok(32_230_861_001_000_000));
    for text in ["1e300", "NaN"] {
        assert_eq!(
            duration(text),
            Err(format!(
                "cannot parse \"{text}\" to a valid duration. It overflows int64"
            ))
        );
    }
    for text in [
        "",
        "1m1h",
        "1x",
        "ms",
        "1",
        "99999999999999999999s",
        "1000y",
        "500y",
        "5m5m",
    ] {
        let expected = if text == "1" {
            Ok(second)
        } else {
            Err(format!(
                "cannot parse {} to a valid duration",
                go_quote(text)
            ))
        };
        assert_eq!(duration(text), expected, "{text}");
    }
}

#[test]
fn answers_are_written_as_prometheus_writes_them() {
    let labels: Labels = [("job".to_owned(), "a\"b\\c\n\r\t\u{1}".to_owned())].into();
    let scalar = Answer::Scalar(Sampled {
        labels: Labels::new(),
        at_ms: 1500,
        value: 1e-7,
    });
    assert_eq!(
        answered(&scalar),
        "{\"status\":\"success\",\"data\":{\"resultType\":\"scalar\",\"result\":[1.5,\"0.0000001\"]}}"
    );
    let text = Answer::Text {
        at_ms: -250,
        value: "hi \"there\"".to_owned(),
    };
    assert_eq!(
        answered(&text),
        "{\"status\":\"success\",\"data\":{\"resultType\":\"string\",\"result\":[-0.25,\"hi \\\"there\\\"\"]}}"
    );
    let vector = Answer::Vector(
        [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e-7,
            1.5e21,
            -0.0,
            2.5,
        ]
        .iter()
        .zip(0..)
        .map(|(value, at_ms)| Sampled {
            labels: labels.clone(),
            at_ms: at_ms * 1001 - 2002,
            value: *value,
        })
        .collect(),
    );
    let metric = "{\"job\":\"a\\\"b\\\\c\\n\\r\\t\\u0001\"}";
    let samples: Vec<String> = [
        "[-2.002,\"NaN\"]",
        "[-1.001,\"+Inf\"]",
        "[0,\"-Inf\"]",
        "[1.001,\"1e-07\"]",
        "[2.002,\"1.5e+21\"]",
        "[3.003,\"-0\"]",
        "[4.004,\"2.5\"]",
    ]
    .iter()
    .map(|value| format!("{{\"metric\":{metric},\"value\":{value}}}"))
    .collect();
    assert_eq!(
        answered(&vector),
        format!(
            "{{\"status\":\"success\",\"data\":{{\"resultType\":\"vector\",\"result\":[{}]}}}}",
            samples.join(",")
        )
    );
    let matrix = Answer::Matrix(vec![
        Stored {
            labels: Labels::new(),
            points: Vec::new(),
        },
        Stored {
            labels: labels.clone(),
            points: vec![
                Point {
                    at_ms: 0,
                    value: 1.0,
                },
                Point {
                    at_ms: 50,
                    value: 1e300,
                },
            ],
        },
    ]);
    assert_eq!(
        answered(&matrix),
        format!("{{\"status\":\"success\",\"data\":{{\"resultType\":\"matrix\",\"result\":[{{\"metric\":{{}}}},{{\"metric\":{metric},\"values\":[[0,\"1\"],[0.050,\"1e+300\"]]}}]}}}}")
    );
}

#[test]
fn a_refusal_is_written_as_prometheus_writes_one() {
    let refused = Refused {
        fault: Fault::Execution,
        message: "no \"luck\"".to_owned(),
    };
    assert_eq!(
        refusal(&refused),
        "{\"status\":\"error\",\"errorType\":\"execution\",\"error\":\"no \\\"luck\\\"\"}"
    );
}
