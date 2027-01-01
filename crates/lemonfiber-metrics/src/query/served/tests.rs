use super::listing::unescaped;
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

fn message(answer: Result<Limited<Answer>, Refused>) -> String {
    answer.map_or_else(|refused| refused.message, |answer| succeeded(&answer))
}

fn written(answer: &Answer) -> String {
    succeeded(&Limited {
        found: answer.clone(),
        truncated: false,
    })
}

#[test]
fn each_fault_is_answered_with_prometheus_status() {
    assert_eq!(
        [Fault::BadData, Fault::Execution, Fault::Timeout].map(status),
        [400, 422, 503]
    );
}

#[test]
fn a_reply_carries_the_status_of_its_answer_or_its_refusal() {
    let (answered_with, said) = replied(&instant(&Two, Some("up"), Some("60"), None, 0));
    let (refused_with, refusing) = replied(&instant(&Two, Some("up +"), None, None, 0));
    assert_eq!(answered_with, 200);
    assert!(said.starts_with("{\"status\":\"success\""), "{said}");
    assert_eq!(refused_with, 400);
    assert!(
        refusing.starts_with("{\"status\":\"error\",\"errorType\":\"bad_data\""),
        "{refusing}"
    );
}

#[test]
fn an_instant_query_reads_its_time_or_takes_now() {
    let answer = |time| message(instant(&Two, Some("up"), time, None, 60_000));
    let at_sixty = "{\"status\":\"success\",\"data\":{\"resultType\":\"vector\",\"result\":[{\"metric\":{\"__name__\":\"up\"},\"value\":[60,\"1\"]}]}}";
    assert_eq!(answer(None), at_sixty);
    assert_eq!(answer(Some("")), at_sixty);
    assert_eq!(answer(Some("60")), at_sixty);
    assert_eq!(answer(Some("1970-01-01T00:01:00Z")), at_sixty);
    assert_eq!(
        answer(Some("soon")),
        "invalid parameter \"time\": cannot parse \"soon\" to a valid timestamp"
    );
    assert!(
        message(instant(&Two, None, None, None, 0)).starts_with("invalid parameter \"query\": ")
    );
}

#[test]
fn a_range_query_reads_its_parameters_in_prometheus_order() {
    let answer = |start, end, step| message(range(&Two, Some("up"), start, end, step, None));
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
        message(range(&Two, None, Some("0"), Some("60"), Some("1m"), None))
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
        written(&scalar),
        "{\"status\":\"success\",\"data\":{\"resultType\":\"scalar\",\"result\":[1.5,\"0.0000001\"]}}"
    );
    let text = Answer::Text {
        at_ms: -250,
        value: "hi \"there\"".to_owned(),
    };
    assert_eq!(
        written(&text),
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
        written(&vector),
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
        written(&matrix),
        format!(
            "{{\"status\":\"success\",\"data\":{{\"resultType\":\"matrix\",\"result\":[{{\"metric\":{{}}}},{{\"metric\":{metric},\"values\":[[0,\"1\"],[0.050,\"1e+300\"]]}}]}}}}"
        )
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

struct Held(Vec<Stored>);

impl Source for Held {
    fn select(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
        _most: usize,
    ) -> Option<Vec<Stored>> {
        Some(
            self.0
                .iter()
                .filter(|stored| wanted(&stored.labels))
                .map(|stored| Stored {
                    labels: stored.labels.clone(),
                    points: stored
                        .points
                        .iter()
                        .filter(|point| (from_ms..=to_ms).contains(&point.at_ms))
                        .copied()
                        .collect(),
                })
                .filter(|stored| !stored.points.is_empty())
                .collect(),
        )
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

/// Three series: `up` for two jobs, one sampled only at 120 s, and `temperature` in a room.
fn held() -> Held {
    let series = |pairs: &[(&str, &str)], at_ms: i64| Stored {
        labels: pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        points: vec![Point { at_ms, value: 1.0 }],
    };
    Held(vec![
        series(&[("__name__", "up"), ("job", "api")], 0),
        series(&[("__name__", "up"), ("job", "db")], 120_000),
        series(&[("__name__", "temperature"), ("room", "hall")], 60_000),
    ])
}

fn read(listed: Result<Limited<Listed>, Refused>) -> String {
    listed.map_or_else(|refused| refused.message, |listed| succeeded(&listed))
}

fn bounds<'a>(matches: &'a [String], start: Option<&'a str>, end: Option<&'a str>) -> Bounds<'a> {
    Bounds {
        matches,
        start,
        end,
        limit: None,
    }
}

#[test]
fn a_limit_is_read_as_go_reads_an_int_and_cuts_a_vector_or_a_matrix_short() {
    assert_eq!(most(None), Ok(None));
    assert_eq!(most(Some("")), Ok(None));
    assert_eq!(most(Some("0")), Ok(None));
    assert_eq!(most(Some("+2")), Ok(Some(2)));
    let refused = |limit| most(Some(limit)).map_err(|refused| refused.message);
    assert_eq!(
        refused("-1"),
        Err("invalid parameter \"limit\": limit must be non-negative".to_owned())
    );
    assert_eq!(
        refused("x"),
        Err("invalid parameter \"limit\": strconv.Atoi: parsing \"x\": invalid syntax".to_owned())
    );
    assert_eq!(
        refused("99999999999999999999"),
        Err("invalid parameter \"limit\": strconv.Atoi: parsing \"99999999999999999999\": value out of range".to_owned())
    );

    let sample = |value| Sampled {
        labels: Labels::new(),
        at_ms: 0,
        value,
    };
    let cut = limited(Answer::Vector(vec![sample(1.0), sample(2.0)]), Some(1));
    assert_eq!(cut.found, Answer::Vector(vec![sample(1.0)]));
    assert!(cut.truncated);
    let whole = limited(Answer::Scalar(sample(1.0)), Some(1));
    assert!(!whole.truncated);
    assert_eq!(
        replied(&Ok(cut)).1,
        "{\"status\":\"success\",\"data\":{\"resultType\":\"vector\",\"result\":[{\"metric\":{},\"value\":[0,\"1\"]}]},\"warnings\":[\"results truncated due to limit\"]}"
    );
    assert_eq!(
        message(range(
            &Two,
            Some(r#"up or label_replace(up, "job", "a", "", "")"#),
            Some("0"),
            Some("60"),
            Some("1m"),
            Some("1")
        )),
        "{\"status\":\"success\",\"data\":{\"resultType\":\"matrix\",\"result\":[{\"metric\":{\"__name__\":\"up\"},\"values\":[[0,\"1\"],[60,\"1\"]]}]},\"warnings\":[\"results truncated due to limit\"]}"
    );
    assert_eq!(
        message(instant(&Two, Some("up"), Some("x"), Some("y"), 0)),
        "invalid parameter \"limit\": strconv.Atoi: parsing \"y\": invalid syntax"
    );
}

#[test]
fn label_names_are_read_of_the_selected_series_within_the_range() {
    let none: [String; 0] = [];
    let up = ["up".to_owned()];
    assert_eq!(
        read(labels(&held(), &bounds(&none, None, None))),
        "{\"status\":\"success\",\"data\":[\"__name__\",\"job\",\"room\"]}"
    );
    assert_eq!(
        read(labels(&held(), &bounds(&up, Some("0"), Some("60")))),
        "{\"status\":\"success\",\"data\":[\"__name__\",\"job\"]}"
    );
    assert_eq!(
        read(labels(
            &held(),
            &bounds(&none, Some("61"), Some("1970-01-01T00:01:59Z"))
        )),
        "{\"status\":\"success\",\"data\":[]}"
    );
    let limited = Bounds {
        limit: Some("1"),
        ..bounds(&none, None, None)
    };
    assert_eq!(
        read(labels(&held(), &limited)),
        "{\"status\":\"success\",\"data\":[\"__name__\"],\"warnings\":[\"results truncated due to limit\"]}"
    );
    assert_eq!(
        read(labels(&held(), &bounds(&none, Some("x"), None))),
        "invalid parameter \"start\": cannot parse \"x\" to a valid timestamp"
    );
    assert_eq!(
        read(labels(&held(), &bounds(&none, None, Some("y")))),
        "invalid parameter \"end\": cannot parse \"y\" to a valid timestamp"
    );
    assert_eq!(
        read(labels(
            &held(),
            &bounds(&["sum(up)".to_owned()], None, None)
        )),
        "\"sum(up)\" is not a series selector"
    );
    assert_eq!(
        read(labels(
            &held(),
            &bounds(&["up offset 1m".to_owned()], None, None)
        )),
        "\"up offset 1m\" is not a series selector"
    );
    assert!(
        read(labels(&held(), &bounds(&["up{".to_owned()], None, None)))
            .starts_with("unexpected end of input")
    );
}

#[test]
fn a_labels_values_are_read_by_its_name_escaped_or_not() {
    let none: [String; 0] = [];
    let either = ["up{job=\"db\"}".to_owned(), "temperature".to_owned()];
    let values = |name: &[u8], matches: &[String]| {
        read(label_values(&held(), name, &bounds(matches, None, None)))
    };
    assert_eq!(
        values(b"job", &none),
        "{\"status\":\"success\",\"data\":[\"api\",\"db\"]}"
    );
    assert_eq!(
        values(b"job", &either),
        "{\"status\":\"success\",\"data\":[\"db\"]}"
    );
    assert_eq!(
        values(b"U___5f__5f_name_5f__5f_", &none),
        "{\"status\":\"success\",\"data\":[\"temperature\",\"up\"]}"
    );
    assert_eq!(values(b"", &none), "invalid label name: \"\"");
    assert_eq!(
        values(b"\xffjob", &none),
        "invalid label name: \"\\xffjob\""
    );
    assert!(values(b"job", &["up{".to_owned()]).starts_with("unexpected end of input"));
}

#[test]
fn a_name_is_unescaped_as_prometheus_unescapes_it() {
    let read = |name: &str| String::from_utf8(unescaped(name.as_bytes())).unwrap_or_default();
    assert_eq!(read("job"), "job");
    assert_eq!(read("U__job"), "job");
    assert_eq!(read("U__a__b"), "a_b");
    assert_eq!(read("U__http_2e_requests"), "http.requests");
    assert_eq!(read("U__http_2E_requests"), "http.requests");
    assert_eq!(read("U__a_1f600_"), "a\u{1f600}");
    assert_eq!(read("U__a_"), "U__a_");
    assert_eq!(read("U__a_2e"), "U__a_2e");
    assert_eq!(read("U__a_10ffff_"), "U__a_10ffff_");
    assert_eq!(read("U__a_d800_"), "U__a_d800_");
    assert_eq!(read("U__a_zz_"), "U__a_zz_");
}

#[test]
fn series_are_read_by_their_labels_only_where_a_selector_is_given() {
    let none: [String; 0] = [];
    let up = ["up".to_owned()];
    assert_eq!(
        read(series(&held(), &bounds(&none, None, None))),
        "no match[] parameter provided"
    );
    assert_eq!(
        read(series(&held(), &bounds(&up, None, None))),
        "{\"status\":\"success\",\"data\":[{\"__name__\":\"up\",\"job\":\"api\"},{\"__name__\":\"up\",\"job\":\"db\"}]}"
    );
    let limited = Bounds {
        limit: Some("1"),
        ..bounds(&up, None, None)
    };
    assert_eq!(
        read(series(&held(), &limited)),
        "{\"status\":\"success\",\"data\":[{\"__name__\":\"up\",\"job\":\"api\"}],\"warnings\":[\"results truncated due to limit\"]}"
    );
    assert_eq!(
        read(series(
            &held(),
            &bounds(&["sum(up)".to_owned()], None, None)
        )),
        "invalid parameter \"match[]\": \"sum(up)\" is not a series selector"
    );
}
