//! What tells the lines of a series apart.

use lemonfiber_metrics::labels::Labels;

use super::super::lines::Named;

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

/// What names `held` where nothing named them before.
fn named(held: &[&[(&str, &str)]]) -> Vec<String> {
    after(&Named::default(), held).by
}

/// What names `held` where `before` named the lines until then.
fn after(before: &Named, held: &[&[(&str, &str)]]) -> Named {
    before.onto(&lines(held).iter().collect::<Vec<_>>())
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
    assert_eq!(named(held), ["name"]);
}

#[test]
fn two_labels_name_the_lines_where_no_one_does_and_every_one_that_differs_where_no_two_do() {
    let two: &[&[(&str, &str)]] = &[
        &[("handler", "proxy"), ("server", "a"), ("zone", "same")],
        &[("handler", "proxy"), ("server", "b"), ("zone", "same")],
        &[("handler", "static"), ("server", "a"), ("zone", "same")],
    ];
    assert_eq!(named(two), ["handler", "server"]);

    let three: &[&[(&str, &str)]] = &[
        &[("a", "1"), ("b", "1"), ("c", "1")],
        &[("a", "2"), ("b", "1"), ("c", "1")],
        &[("a", "1"), ("b", "2"), ("c", "1")],
        &[("a", "1"), ("b", "1"), ("c", "2")],
        &[("a", "2"), ("b", "2"), ("c", "1")],
        &[("a", "2"), ("b", "1"), ("c", "2")],
        &[("a", "1"), ("b", "2"), ("c", "2")],
    ];
    assert_eq!(named(three), ["a", "b", "c"]);
}

#[test]
fn one_line_is_named_by_nothing_and_an_empty_label_is_none() {
    assert!(named(&[&[("model", "album")]]).is_empty());
    assert!(named(&[]).is_empty());
    assert_eq!(
        named(&[&[("name", "a"), ("group", "")], &[("name", "b")]]),
        ["name"]
    );
}

#[test]
fn the_labels_that_named_the_lines_stay_while_they_name_each_of_them_apart() {
    let held: &[&[(&str, &str)]] = &[
        &[("key", "longer-a"), ("name", "a")],
        &[("key", "longer-b"), ("name", "b")],
    ];
    let by_key = Named {
        by: vec!["key".to_owned()],
        ..Named::default()
    };
    assert_eq!(after(&by_key, held), by_key);
    assert_eq!(after(&by_key, &[&[("key", "longer-a")]]), by_key);
    assert_eq!(after(&by_key, &[]), by_key);
    assert_eq!(
        after(&by_key, &[&[("name", "a")], &[("name", "b")]]).by,
        ["name"]
    );
}

#[test]
fn a_label_needed_for_one_scrape_stays_so_the_names_never_go_back_and_forth() {
    let calm: &[&[(&str, &str)]] = &[
        &[("name", "sonarr"), ("success", "true")],
        &[("name", "radarr"), ("success", "true")],
    ];
    let odd: &[&[(&str, &str)]] = &[
        &[("name", "sonarr"), ("success", "true")],
        &[("name", "sonarr"), ("success", "false")],
        &[("name", "radarr"), ("success", "true")],
    ];
    let mut now = after(&Named::default(), calm);
    assert_eq!(now.by, ["name"]);
    now = after(&now, odd);
    assert_eq!(now.by, ["name", "success"]);
    for held in [calm, odd, calm] {
        now = after(&now, held);
        assert_eq!(now.by, ["name", "success"]);
    }
}

#[test]
fn labels_that_take_turns_telling_the_lines_apart_settle_on_all_of_them() {
    let one: &[&[(&str, &str)]] = &[
        &[("a", "1"), ("b", "1"), ("c", "1")],
        &[("a", "2"), ("b", "1"), ("c", "1")],
    ];
    let other: &[&[(&str, &str)]] = &[
        &[("a", "1"), ("b", "1"), ("c", "1")],
        &[("a", "1"), ("b", "2"), ("c", "1")],
    ];
    let mut now = Named::default();
    let mut drawn = Vec::new();
    for held in [one, other, one, other, one, other] {
        now = after(&now, held);
        if drawn.last() != Some(&now.by) {
            drawn.push(now.by.clone());
        }
    }
    assert_eq!(drawn, [vec!["a"], vec!["b"], vec!["a", "b"]]);
}

#[test]
fn a_line_that_would_have_no_name_is_named_by_its_target_too() {
    let held: &[&[(&str, &str)]] = &[&[("zone", "north")], &[]];
    let now = after(&Named::default(), held);
    assert_eq!(now.by, ["job", "zone"]);
    assert_eq!(after(&now, &[&[]]), now);
    assert_eq!(after(&now, held), now);
}
