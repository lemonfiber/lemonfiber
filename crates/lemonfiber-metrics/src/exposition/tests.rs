use super::{kind_of, read, Kind, Unreadable};
use crate::labels::{Labels, NAME};

fn labels(pairs: &[(&str, &str)]) -> Labels {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

#[test]
fn a_page_reads_each_sample_its_labels_value_and_timestamp_and_the_kind_of_each_family() {
    let page = "# HELP sonarr_queue_total Items queued.\n\
                # TYPE sonarr_queue_total counter\n\
                sonarr_queue_total{instance=\"a\",kind=\"tv\"} 12 1700000000000\n\
                \n\
                # TYPE up gauge\n\
                up 1\n\
                # a comment\n\
                http_duration_seconds_bucket{le=\"+Inf\",} 4\r\n";
    let read = read(page);
    let Ok(read) = read else {
        unreachable!("{read:?}");
    };
    assert_eq!(read.samples.len(), 3);
    assert_eq!(
        read.samples
            .first()
            .map(|one| (&one.labels, one.value, one.at_ms)),
        Some((
            &labels(&[
                (NAME, "sonarr_queue_total"),
                ("instance", "a"),
                ("kind", "tv")
            ]),
            12.0,
            Some(1_700_000_000_000)
        ))
    );
    assert_eq!(
        read.samples.get(2).map(|one| &one.labels),
        Some(&labels(&[
            (NAME, "http_duration_seconds_bucket"),
            ("le", "+Inf")
        ]))
    );
    assert_eq!(kind_of(&read.kinds, "sonarr_queue_total"), Kind::Counter);
    assert_eq!(kind_of(&read.kinds, "up"), Kind::Gauge);
    assert_eq!(kind_of(&read.kinds, "nowhere"), Kind::Untyped);
}

#[test]
fn the_parts_of_a_histogram_and_a_summary_are_of_their_family_and_nothing_else_is() {
    let Ok(read) = read(
        "# TYPE latency histogram\n# TYPE rpc summary\n# TYPE ups_total counter\n\
         # TYPE weird untyped\n",
    ) else {
        unreachable!();
    };
    for part in ["latency_bucket", "latency_sum", "latency_count"] {
        assert_eq!(kind_of(&read.kinds, part), Kind::Histogram, "{part}");
    }
    assert_eq!(kind_of(&read.kinds, "rpc_count"), Kind::Summary);
    assert_eq!(kind_of(&read.kinds, "ups_total_count"), Kind::Untyped);
    assert_eq!(kind_of(&read.kinds, "weird"), Kind::Untyped);
}

#[test]
fn a_label_value_reads_its_escapes_and_keeps_any_other_backslash_as_written() {
    let Ok(read) = read("m{a=\"x\\\"y\\\\z\\nw\\t\"} -Inf\n") else {
        unreachable!();
    };
    let Some(one) = read.samples.first() else {
        unreachable!();
    };
    assert_eq!(
        one.labels.get("a").map(String::as_str),
        Some("x\"y\\z\nw\\t")
    );
    assert!(one.value.is_infinite() && one.value.is_sign_negative());
}

#[test]
fn a_label_with_an_empty_value_is_no_label() {
    let Ok(read) = read("m{a=\"\",b=\"x\"} 1\n") else {
        unreachable!();
    };
    assert_eq!(
        read.samples.first().map(|one| one.labels.clone()),
        Some(labels(&[(NAME, "m"), ("b", "x")]))
    );
}

#[test]
fn every_value_the_format_writes_is_read() {
    for (word, value) in [
        ("+Inf", f64::INFINITY),
        ("Inf", f64::INFINITY),
        ("-inf", f64::NEG_INFINITY),
        ("+Infinity", f64::INFINITY),
        ("1.5e3", 1500.0),
        ("-0.25", -0.25),
        ("+7", 7.0),
    ] {
        let page = format!("m {word}\n");
        assert_eq!(
            read(&page)
                .ok()
                .and_then(|read| read.samples.first().map(|one| one.value.to_bits())),
            Some(value.to_bits()),
            "{word}"
        );
    }
    for word in ["NaN", "nan"] {
        let nan = read(&format!("m {word}\n"))
            .ok()
            .and_then(|read| read.samples.first().map(|one| one.value));
        assert!(nan.is_some_and(f64::is_nan), "{word}");
    }
}

#[test]
fn a_series_held_twice_is_kept_once_and_counted() {
    let Ok(read) = read("m{a=\"1\"} 1\nm{a=\"1\"} 2\nm{a=\"2\"} 3\n") else {
        unreachable!();
    };
    assert_eq!(read.samples.len(), 2);
    assert_eq!(
        read.samples.first().map(|one| one.value.to_bits()),
        Some(1.0_f64.to_bits())
    );
    assert_eq!(read.repeated, 1);
}

#[test]
fn a_line_written_wrong_refuses_the_whole_page_naming_the_line_and_why() {
    for (page, why) in [
        ("ok 1\n9bad 1\n", "line 2: 9bad is no series name"),
        ("m\n", "line 1: m has no value"),
        ("m one\n", "line 1: one is no value"),
        ("m 1e\n", "line 1: 1e is no value"),
        ("m 1 now\n", "line 1: now is no timestamp in milliseconds"),
        ("m 1 2 3\n", "line 1: 3 follows the timestamp"),
        ("m{a=1} 1\n", "line 1: a's value is not quoted"),
        ("m{a=\"1} 1\n", "line 1: a's value is not closed"),
        ("m{a} 1\n", "line 1: a label is written name=\"value\""),
        ("m{9a=\"1\"} 1\n", "line 1: 9a is no label name"),
        ("m{__name__=\"x\"} 1\n", "line 1: __name__ is no label name"),
        ("m{a=\"1\",a=\"2\"} 1\n", "line 1: a is labelled twice"),
        (
            "m{a=\"1\" b=\"2\"} 1\n",
            "line 1: labels are separated by commas and closed by a brace",
        ),
        (
            "# TYPE m\n",
            "line 1: a type comment names a family and one kind",
        ),
        (
            "# TYPE m counter extra\n",
            "line 1: a type comment names a family and one kind",
        ),
        ("# TYPE 1m counter\n", "line 1: 1m is no family name"),
        ("# TYPE m meter\n", "line 1: meter is no kind a family is"),
        (
            "# TYPE m counter\n# TYPE m gauge\n",
            "line 2: m is typed twice",
        ),
    ] {
        assert_eq!(
            read(page)
                .map(|_| ())
                .map_err(|wrong: Unreadable| wrong.to_string()),
            Err(why.to_owned()),
            "{page}"
        );
    }
}
