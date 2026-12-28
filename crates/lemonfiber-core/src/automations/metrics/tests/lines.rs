//! What tells the lines of a series apart.

use lemonfiber_metrics::labels::Labels;

use super::super::lines::named_by;

/// The lines each of `held` labels, every one with the labels all of a target's lines share.
fn lines(held: &[&[(&str, &str)]]) -> Vec<Labels> {
    let shared = [
        ("__name__", "results"),
        ("job", "gatus"),
        ("instance", "gatus:8080"),
    ];
    held.iter()
        .map(|own| {
            own.iter()
                .chain(&shared)
                .map(|(label, value)| ((*label).to_owned(), (*value).to_owned()))
                .collect()
        })
        .collect()
}

fn named(held: &[&[(&str, &str)]], before: &[&str]) -> Vec<String> {
    let lines = lines(held);
    let before: Vec<String> = before.iter().map(|label| (*label).to_owned()).collect();
    named_by(&lines.iter().collect::<Vec<_>>(), &before)
}

#[test]
fn the_one_label_that_reads_shortest_names_the_lines_where_one_tells_them_apart() {
    let held: &[&[(&str, &str)]] = &[
        &[("key", "_gatus"), ("name", "Gatus"), ("type", "HTTP")],
        &[
            ("group", "lemonfiber"),
            ("key", "lemonfiber_sonarr"),
            ("name", "sonarr"),
            ("type", "HTTP"),
        ],
        &[
            ("group", "lemonfiber"),
            ("key", "lemonfiber_gluetun"),
            ("name", "gluetun"),
            ("type", "TCP"),
        ],
    ];
    assert_eq!(named(held, &[]), ["name"]);
}

#[test]
fn two_labels_name_the_lines_where_no_one_does_and_every_one_that_differs_where_no_two_do() {
    let two: &[&[(&str, &str)]] = &[
        &[("handler", "proxy"), ("server", "a"), ("zone", "same")],
        &[("handler", "proxy"), ("server", "b"), ("zone", "same")],
        &[("handler", "static"), ("server", "a"), ("zone", "same")],
    ];
    assert_eq!(named(two, &[]), ["handler", "server"]);

    let three: &[&[(&str, &str)]] = &[
        &[("a", "1"), ("b", "1"), ("c", "1")],
        &[("a", "2"), ("b", "1"), ("c", "1")],
        &[("a", "1"), ("b", "2"), ("c", "1")],
        &[("a", "1"), ("b", "1"), ("c", "2")],
        &[("a", "2"), ("b", "2"), ("c", "1")],
        &[("a", "2"), ("b", "1"), ("c", "2")],
        &[("a", "1"), ("b", "2"), ("c", "2")],
    ];
    assert_eq!(named(three, &[]), ["a", "b", "c"]);
}

#[test]
fn one_line_is_named_by_nothing_and_an_empty_label_is_none() {
    assert!(named(&[&[("model", "album")]], &[]).is_empty());
    assert!(named(&[], &[]).is_empty());
    assert_eq!(
        named(&[&[("name", "a"), ("group", "")], &[("name", "b")]], &[]),
        ["name"]
    );
}

#[test]
fn the_labels_that_named_the_lines_before_stay_while_they_tell_them_apart() {
    let held: &[&[(&str, &str)]] = &[
        &[("key", "longer-a"), ("name", "a")],
        &[("key", "longer-b"), ("name", "b")],
    ];
    assert_eq!(named(held, &["key"]), ["key"]);
    assert_eq!(named(&[&[("key", "longer-a")]], &["key"]), ["key"]);
    assert_eq!(named(&[], &["key"]), ["key"]);
    assert_eq!(named(held, &["gone"]), ["name"]);
    assert!(named(&[&[("name", "a")]], &["gone"]).is_empty());
}
