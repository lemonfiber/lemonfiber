use lemonfiber_core::model::{
    HouseholdMember, HouseholdReport, MemberEntry, MemberStanding, WayIn,
};

use super::super::household;

/// The household list of one member standing as `standing`, whose way in is said as `said`.
fn listed(standing: MemberStanding, claimed: bool, said: &str) -> String {
    let report = HouseholdReport {
        members: vec![HouseholdMember {
            name: "Ana".to_owned(),
            claimed,
            standing,
            entry: MemberEntry {
                way_in: Some(WayIn::NotKnown),
                way_said: Some(said.to_owned()),
                ..MemberEntry::default()
            },
            ..HouseholdMember::default()
        }],
        available: true,
        ..HouseholdReport::default()
    };
    household(&report).text()
}

/// How each member gets in is on their own line, whichever way it is, beside when they were
/// last seen where the account is theirs.
#[test]
fn how_each_member_gets_in_is_on_their_own_line() {
    let theirs = listed(MemberStanding::Active, true, "gets in somehow");
    assert!(
        theirs.contains("no sign-in recorded · gets in somehow"),
        "{theirs}"
    );
    for standing in [MemberStanding::Active, MemberStanding::Invited] {
        let out = listed(standing, false, "gets in somehow");
        assert!(out.contains("gets in somehow"), "{out}");
        assert!(!out.contains("nobody has"), "said twice: {out}");
    }
}
