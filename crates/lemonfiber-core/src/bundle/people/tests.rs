use std::collections::BTreeSet;

use super::{plays, DEALS_WITH_NOBODY, DEALS_WITH_PEOPLE};

/// A capability added to the vocabulary is put on one list or the other: one on neither would
/// leave its log out saying that nothing is known of it, and one on both would let it in.
#[test]
fn every_capability_deals_with_the_people_of_the_household_or_is_said_not_to() {
    let mut named: Vec<&str> = DEALS_WITH_PEOPLE
        .iter()
        .chain(&DEALS_WITH_NOBODY)
        .map(|(capability, _)| *capability)
        .collect();
    named.sort_unstable();
    let said: BTreeSet<&str> = named.iter().copied().collect();
    assert_eq!(said.len(), named.len(), "one is on both: {named:?}");
    let facets = lemonfiber_contract::capabilities::FACETS;
    let known = lemonfiber_contract::capabilities::all();
    let known: BTreeSet<&str> = known
        .iter()
        .map(|one| one.name)
        .filter(|name| !facets.contains(name))
        .collect();
    assert_eq!(said, known);
}

#[test]
fn a_line_about_what_is_played_is_known_in_any_case_and_no_other_is() {
    for line in [
        "Playback stopped reported by app Web 10 playing Alpha",
        "NowPlaying: Alpha",
        "User ana WATCHED Alpha",
        "Transcoding /films/alpha.mkv",
    ] {
        assert!(plays(line), "{line}");
    }
    for line in ["Imported Alpha", "Upstream refused the connection"] {
        assert!(!plays(line), "{line}");
    }
}
