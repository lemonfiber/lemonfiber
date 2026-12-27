use std::collections::{BTreeMap, BTreeSet};

use super::unmet;

/// `front` and `back`, each behind a fence, `helper` running inside `front`, `plain` waiting
/// for `back` to be healthy and restarted with nothing, and `other` in a profile of its own.
const PROJECT: &str = "\
services:
  front:
    profiles: [core]
    depends_on:
      front-fence: {condition: service_healthy, restart: true}
  front-fence:
    profiles: [core]
  helper:
    profiles: [core]
    depends_on:
      front: {condition: service_healthy, restart: true}
  back:
    profiles: [core]
    depends_on:
      back-fence: {condition: service_healthy, restart: true}
  back-fence:
    profiles: [core]
  plain:
    depends_on:
      absent: {condition: service_healthy}
      front: {condition: service_healthy, restart: false}
  absent: {}
  other:
    profiles: [apart]
    depends_on:
      other-fence: {condition: service_healthy, restart: true}
  other-fence:
    profiles: [apart]
";

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// What restarting `named` of the project, `over` layered on it, meets where the engine holds
/// `held` and the core profile is active.
fn met(over: &str, named: &[&str], held: &[&str]) -> BTreeMap<String, Vec<String>> {
    let named: Vec<String> = named.iter().map(|name| (*name).to_owned()).collect();
    unmet(
        &[PROJECT.to_owned(), over.to_owned()],
        &set(&["core"]),
        &named,
        &set(held),
    )
}

fn one(service: &str, missing: &str) -> BTreeMap<String, Vec<String>> {
    BTreeMap::from([(service.to_owned(), vec![missing.to_owned()])])
}

#[test]
fn a_restart_of_everything_names_each_active_service_whose_companion_has_no_container() {
    let all = ["front", "front-fence", "helper", "back", "back-fence"];

    assert_eq!(met("", &[], &all), BTreeMap::new());
    assert_eq!(
        met("", &[], &["front", "helper", "back", "back-fence"]),
        one("front", "front-fence")
    );
    assert_eq!(
        met("", &[], &["front", "front-fence", "helper", "back-fence"]),
        BTreeMap::new(),
        "one without a container that nothing is restarted with is waited for by nothing"
    );
}

#[test]
fn a_restart_naming_a_service_waits_only_for_what_it_restarts() {
    assert_eq!(met("", &["front"], &["front", "helper"]), BTreeMap::new());
    assert_eq!(
        met("", &["front"], &["helper"]),
        one("helper", "front"),
        "a service inside the one named is restarted with it"
    );
    assert_eq!(
        met("", &["front", "front-fence"], &["front", "helper"]),
        one("front", "front-fence")
    );
}

#[test]
fn a_file_layered_over_the_project_has_the_last_word_on_what_waits() {
    for changed in [
        "{condition: service_healthy, restart: false}",
        "{condition: service_started, restart: true}",
        "{condition: service_healthy, restart: true, required: false}",
    ] {
        let over = format!("services:\n  front:\n    depends_on:\n      front-fence: {changed}\n");
        assert_eq!(
            met(&over, &[], &["front", "helper", "back", "back-fence"]),
            BTreeMap::new(),
            "{changed}"
        );
    }
}
