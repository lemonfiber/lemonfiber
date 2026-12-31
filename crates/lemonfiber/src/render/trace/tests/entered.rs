use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{
    ChosenAt, HouseholdMember, HouseholdReport, LockedHow, MemberEntry, MemberLocked,
    MemberStanding, PasswordChosen, WayIn,
};

use super::super::household;

/// The household list of one member standing as `standing`, whose way in is said as `said`.
fn listed(standing: MemberStanding, claimed: bool, said: &str) -> String {
    let entry = MemberEntry {
        way_in: Some(WayIn::NotKnown),
        way_said: Some(said.to_owned()),
        ..MemberEntry::default()
    };
    entered(standing, claimed, entry)
}

/// The household list of one member standing as `standing`, who gets in as `entry` says.
fn entered(standing: MemberStanding, claimed: bool, entry: MemberEntry) -> String {
    let report = HouseholdReport {
        members: vec![HouseholdMember {
            name: "Ana".to_owned(),
            claimed,
            standing,
            entry,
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

/// Every moment is shown behind the sentence it belongs to, since the sentence holds none.
#[test]
fn every_moment_stands_behind_the_sentence_it_belongs_to() {
    let at = |day: u64| Instant::from_seconds(1_767_225_600 + day * 86_400);
    let entry = MemberEntry {
        way_in: Some(WayIn::Password),
        way_said: Some("gets in somehow".to_owned()),
        chosen: Some(PasswordChosen {
            at: at(4),
            by: ChosenAt::Page,
        }),
        code_used: Some(at(2)),
        invited_at: Some(at(1)),
        link_until: Some(at(3)),
        tried_at: Some(at(5)),
        locked: Some(MemberLocked {
            at: at(6),
            until: at(7),
            standing: LockedHow::Held,
            said: "was locked".to_owned(),
        }),
        ..MemberEntry::default()
    };
    let left_off = entry.locked.clone().map(|lock| MemberLocked {
        standing: LockedHow::LeftOff,
        ..lock
    });
    let off = MemberEntry {
        locked: left_off,
        ..entry.clone()
    };

    let held = entered(MemberStanding::Active, true, entry);
    let off = entered(MemberStanding::Active, true, off);

    let behind = format!(
        "gets in somehow (invited {}, signed in with the code {}, link until {}, chosen {}, \
         tried {})",
        at(1).said(),
        at(2).said(),
        at(3).said(),
        at(4).said(),
        at(5).said()
    );
    assert!(held.contains(&behind), "{held}");
    let lock = format!(
        "was locked (locked {}, until {})",
        at(6).said(),
        at(7).said()
    );
    assert!(held.contains(&lock), "{held}");
    assert!(
        off.contains(&format!("was locked (locked {})", at(6).said())),
        "{off}"
    );
}

/// Somebody whose account is held outside the stack is said to have accepted there or not, and
/// nothing of a password.
#[test]
fn a_member_whose_account_is_held_elsewhere_is_said_to_have_accepted_or_not() {
    for (standing, accepted, words) in [
        (
            MemberStanding::Active,
            true,
            "gets in with the account they have at accounts.example",
        ),
        (
            MemberStanding::Invited,
            false,
            "has not accepted yet with the account they have at accounts.example",
        ),
        (
            MemberStanding::Expired,
            false,
            "accounts.example, and the invitation ran out",
        ),
    ] {
        let entry = MemberEntry {
            own_account: Some("accounts.example".to_owned()),
            accepted: Some(accepted),
            ..MemberEntry::default()
        };

        let said = entered(standing, accepted, entry);

        assert!(said.contains(words), "{said}");
        assert!(!said.contains("password"), "{said}");
    }
}
