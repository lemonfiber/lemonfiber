//! The exporter a service is scraped through, held to a port, a path and series names a
//! query names bare.

use super::super::Metrics;
use super::{plain, wrong, NONE};

fn metered_wrong(metrics: &Metrics) -> Vec<String> {
    let none = NONE;
    let mut one = plain(&none);
    one.metrics = Some(metrics);
    wrong(&one)
}

fn exporter(port: u16, path: &str, series: &[&str]) -> Metrics {
    Metrics {
        port,
        path: path.to_owned(),
        series: series.iter().map(|name| (*name).to_owned()).collect(),
    }
}

#[test]
fn an_exporter_naming_a_port_a_path_and_its_series_breaks_nothing() {
    let read: Result<Metrics, _> = toml::from_str(
        "port = 9707\npath = \"/metrics\"\nseries = [\"sonarr_queue_total\", \"job:rate5m\"]",
    );
    let declared = exporter(9707, "/metrics", &["sonarr_queue_total", "job:rate5m"]);
    assert_eq!(read.ok().as_ref(), Some(&declared));
    assert_eq!(metered_wrong(&declared), Vec::<String>::new());
    let unknown: Result<Metrics, _> =
        toml::from_str("port = 1\npath = \"/m\"\nseries = [\"a\"]\nevery = 5");
    assert!(unknown.is_err());
}

#[test]
fn an_exporter_naming_nothing_to_scrape_is_refused_under_the_part_it_names() {
    let said = metered_wrong(&exporter(0, "metrics", &[]));
    assert_eq!(
        said,
        vec![
            "service jellyfin.metrics.port: 0 is no port an exporter answers on".to_owned(),
            "service jellyfin.metrics.path: metrics is no path an exporter answers at: it starts \
             with / and holds no space"
                .to_owned(),
            "service jellyfin.metrics.series: names no series, and the proof holds an exporter \
             to the series it declares"
                .to_owned(),
        ]
    );
    let spaced = metered_wrong(&exporter(9707, "/a b", &["up"]));
    assert_eq!(spaced.len(), 1, "{spaced:#?}");
}

#[test]
fn a_series_is_named_as_a_query_names_it_and_only_once() {
    let said = metered_wrong(&exporter(
        9707,
        "/metrics",
        &[
            "9lives",
            "queue-total",
            "queue_total",
            "queue_total",
            ":ok",
            "_ok",
        ],
    ));
    assert_eq!(
        said,
        vec![
            "service jellyfin.metrics.series: 9lives is no series name: a letter, _ or : first, \
             then letters, digits, _ and :"
                .to_owned(),
            "service jellyfin.metrics.series: queue-total is no series name: a letter, _ or : \
             first, then letters, digits, _ and :"
                .to_owned(),
            "service jellyfin.metrics.series: names queue_total twice".to_owned(),
        ]
    );
    assert!(!super::super::is_series_name(""));
}
