//! What each target's dashboard is named after, and what is left unmonitored.

use super::super::targets::derived;
use super::{Declared, declared, exporter};
use crate::topology::Topology;

/// What each target of `services`, all placed plainly, is drawn as, and what is unmonitored.
fn drawn(services: &[Declared<'_>]) -> (Vec<(String, String)>, Vec<String>) {
    let targets = derived(services.iter().copied(), &Topology::default());
    (
        targets
            .scraped
            .into_iter()
            .map(|target| (target.service, target.drawn_as))
            .collect(),
        targets.unmonitored,
    )
}

fn pairs(named: &[(&str, &str)]) -> Vec<(String, String)> {
    named
        .iter()
        .map(|(service, drawn_as)| ((*service).to_owned(), (*drawn_as).to_owned()))
        .collect()
}

#[test]
fn an_adapters_exporter_is_drawn_as_the_service_it_fronts_which_is_then_monitored() {
    let metrics = exporter(8080, &["songs"]);
    let (named, unmonitored) = drawn(&[
        declared("navidrome", None, None),
        declared("navidrome-adapter", Some(&metrics), Some("navidrome")),
        declared("seerr", None, None),
        declared("seerr-adapter", None, Some("seerr")),
    ]);
    assert_eq!(named, pairs(&[("navidrome-adapter", "navidrome")]));
    assert_eq!(
        unmonitored,
        vec!["seerr".to_owned(), "seerr-adapter".to_owned()]
    );
}

#[test]
fn an_adapter_in_front_of_a_service_with_an_exporter_of_its_own_keeps_its_own_name() {
    let metrics = exporter(8080, &["songs"]);
    let (named, unmonitored) = drawn(&[
        declared("navidrome", Some(&metrics), None),
        declared("navidrome-adapter", Some(&metrics), Some("navidrome")),
    ]);
    assert_eq!(
        named,
        pairs(&[
            ("navidrome", "navidrome"),
            ("navidrome-adapter", "navidrome-adapter")
        ])
    );
    assert!(unmonitored.is_empty());
}

#[test]
fn no_two_targets_are_ever_drawn_as_the_same_service() {
    let metrics = exporter(8080, &["songs"]);
    let (named, unmonitored) = drawn(&[
        declared("navidrome", None, None),
        declared("one-adapter", Some(&metrics), Some("navidrome")),
        declared("other-adapter", Some(&metrics), Some("navidrome")),
        declared("before-one", Some(&metrics), Some("one-adapter")),
    ]);
    assert_eq!(
        named,
        pairs(&[
            ("before-one", "before-one"),
            ("one-adapter", "one-adapter"),
            ("other-adapter", "other-adapter")
        ])
    );
    assert!(unmonitored.is_empty());
}
