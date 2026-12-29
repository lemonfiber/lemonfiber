//! What the household view says of an account nobody has claimed.

use super::*;

/// An account nobody claimed that is no invitation says so, and is not counted as one.
#[test]
fn an_account_nobody_claimed_is_not_counted_as_an_invitation() {
    let report = HouseholdReport {
        members: vec![HouseholdMember {
            name: "Guest".to_owned(),
            claimed: false,
            standing: MemberStanding::Active,
            ..HouseholdMember::default()
        }],
        available: true,
        ..HouseholdReport::default()
    };

    let text = household(&report).text();
    assert!(
        text.contains("nobody has claimed the account, and lemonfiber did not invite it"),
        "{text}"
    );
    assert!(!text.contains("invitation(s)"), "{text}");
}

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
