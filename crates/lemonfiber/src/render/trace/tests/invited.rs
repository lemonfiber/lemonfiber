//! An invitation nobody took up, in the household view.

use super::*;

/// An invitation that ran out says so, rather than reading as one still standing.
#[test]
fn an_invitation_that_ran_out_says_so() {
    let report = HouseholdReport {
        members: vec![HouseholdMember {
            name: "Bo".to_owned(),
            claimed: false,
            standing: MemberStanding::Expired,
            ..HouseholdMember::default()
        }],
        available: true,
        ..HouseholdReport::default()
    };

    let text = household(&report).text();
    assert!(
        text.contains("invited, and it ran out before anybody set a password"),
        "{text}"
    );
}

/// A declined invitation says so, and what the operator can do about it.
#[test]
fn a_declined_invitation_says_what_is_left_to_do() {
    let report = HouseholdReport {
        members: vec![HouseholdMember {
            name: "Ana".to_owned(),
            claimed: false,
            standing: MemberStanding::Declined,
            ..HouseholdMember::default()
        }],
        available: true,
        ..HouseholdReport::default()
    };

    let text = household(&report).text();
    assert!(
        text.contains("invited, and they declined it — remove the account or reissue it"),
        "{text}"
    );
    assert!(!text.contains("switched off — reissue"), "{text}");
}
