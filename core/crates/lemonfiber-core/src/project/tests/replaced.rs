//! A part a choice of filler passed over is written out of its form.

use serde_norway::Value as Yaml;

use super::{carried, entry};
use crate::project::{generated, Reading, REPLACED};
use crate::wiring::Chosen;

fn profiles(entry: &Yaml) -> Vec<String> {
    entry
        .get("profiles")
        .and_then(Yaml::as_sequence)
        .map(|profiles| {
            profiles
                .iter()
                .filter_map(|one| one.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_part_passed_over_is_written_under_a_profile_no_form_starts() {
    let manifest = carried();
    let chosen = Chosen::read(Some("indexer.search=nzbhydra2"));

    let project = generated(&manifest, &[], &chosen, &Reading::bare());

    let replaced = REPLACED.to_owned();
    assert!(profiles(&entry(&project, "prowlarr")).contains(&replaced));
    assert!(!profiles(&entry(&project, "nzbhydra2")).contains(&replaced));
    assert!(!entry(&project, "prowlarr").is_null());
}

/// A part passed over that no fence can be written for stays out of its form as passed
/// over, and is not named among what a start leaves out for want of one.
#[test]
fn a_part_passed_over_is_not_named_as_left_out_for_want_of_a_fence() {
    let manifest = carried();
    let installed = crate::test_support::adapted::installed_parts();
    let guard = lemonfiber_manifest::container::EGRESS_GUARD;
    let of = |chosen: &Chosen| generated(&manifest, &installed, chosen, &Reading::bare());
    let named = |project: &crate::project::Project| {
        project
            .unfenced
            .iter()
            .any(|(service, _)| service == "gluetun-adapter")
    };

    let declined = of(&Chosen::read(None).declining(guard));

    assert!(named(&of(&Chosen::read(None))));
    assert!(!named(&declined));
    assert!(profiles(&entry(&declined, "gluetun-adapter")).contains(&REPLACED.to_owned()));
}
