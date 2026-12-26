use crate::refusing::tests::siblings::{refused_at, running};

/// The refusals said where `id` names what it runs beside.
fn refused<'a>(said: &'a [String], id: &str) -> Vec<&'a String> {
    refused_at(said, id, "with")
}

#[test]
fn a_service_may_run_beside_another_of_its_plugin() {
    let said = running("", &[("komga-sync", "with = \"komga\"")]);
    assert!(refused(&said, "komga-sync").is_empty(), "{said:?}");
    assert!(refused(&said, "komga").is_empty(), "{said:?}");
}

#[test]
fn a_name_that_is_no_other_service_of_the_plugin_is_refused() {
    for named in ["komga-cache", "komga-sync"] {
        let said = running("", &[("komga-sync", &format!("with = \"{named}\""))]);
        let refused = refused(&said, "komga-sync");
        assert_eq!(refused.len(), 1, "{named}: {said:?}");
        assert!(
            refused
                .iter()
                .all(|one| one.contains(&format!("names {named}, which is no other service"))),
            "{named}: {said:?}"
        );
    }
}

#[test]
fn services_that_run_beside_each_other_in_a_ring_are_each_refused() {
    let said = running(
        "with = \"komga-sync\"\n",
        &[("komga-sync", "with = \"komga\"")],
    );
    for id in ["komga", "komga-sync"] {
        let refused = refused(&said, id);
        assert_eq!(refused.len(), 1, "{id}: {said:?}");
        assert!(
            refused
                .iter()
                .all(|one| one.contains("come back to this one")),
            "{id}: {said:?}"
        );
    }
}

#[test]
fn a_service_running_beside_a_ring_it_is_not_part_of_is_refused_nothing_of_its_own() {
    let said = running(
        "with = \"komga-sync\"\n",
        &[
            ("komga-sync", "with = \"komga-tasks\""),
            ("komga-tasks", "with = \"komga-sync\""),
        ],
    );
    assert!(refused(&said, "komga").is_empty(), "{said:?}");
    for id in ["komga-sync", "komga-tasks"] {
        assert_eq!(refused(&said, id).len(), 1, "{id}: {said:?}");
    }
}
