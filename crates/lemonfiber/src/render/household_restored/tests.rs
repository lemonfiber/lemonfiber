use lemonfiber_core::app::putting_back::Noted;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{
    HouseholdAfterRestore, HouseholdForetold, HouseholdRestored, HouseholdToldBy, KeptOut,
    KeptOutHow,
};

use super::{foretold, restored, standing};

/// `lines` as one line of single spaces.
fn said(lines: &crate::render::Lines) -> String {
    let text = lines.text();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bea removed again and Cas switched off.
fn two() -> Vec<KeptOut> {
    vec![
        KeptOut {
            name: "Bea".to_owned(),
            how: KeptOutHow::Removed,
            again: None,
        },
        KeptOut {
            name: "Cas".to_owned(),
            how: KeptOutHow::SwitchedOff,
            again: Some("lemonfiber reissue Cas".to_owned()),
        },
    ]
}

#[test]
fn a_restore_without_the_households_accounts_says_nothing_of_them() {
    assert_eq!(foretold(None).text(), "");
    assert_eq!(restored(&HouseholdRestored::default()).text(), "");
    assert_eq!(standing(None).text(), "");
}

#[test]
fn how_a_restore_tells_who_left_is_said_before_it_begins() {
    let before = |kept_out, noted: &[&str], why: Option<&str>| {
        said(&foretold(Some(&HouseholdForetold {
            kept_out,
            noted: noted.iter().map(|one| (*one).to_owned()).collect(),
            why: why.map(str::to_owned),
        })))
    };
    let asked = before(HouseholdToldBy::Asked, &["Bea"], None);
    assert!(asked.contains("first asked who is in the household now"));
    assert!(asked.contains("removed again: Bea."), "{asked}");
    assert!(asked.contains("the password they had when"), "{asked}");
    let noted = before(HouseholdToldBy::Untold, &[], Some("nobody can say"));
    assert!(noted.contains("only whom lemonfiber removed itself"));
    assert!(noted.contains("because nobody can say."), "{noted}");
}

#[test]
fn what_a_restore_did_for_the_household_is_said_with_what_to_do() {
    let done = said(&restored(&HouseholdRestored {
        kept_out: two(),
        invite_again: vec!["Dirk".to_owned()],
        household_untold: Some("Not all could be told.".to_owned()),
        household_noted: vec![Noted {
            target: "Ada".to_owned(),
            because: "she stays on".to_owned(),
        }],
        household_shut: None,
    }));
    for part in [
        "Bea was removed again",
        "Cas is switched off. For a new way in: lemonfiber reissue Cas",
        "invite them again: Dirk.",
        "Not all could be told.",
        "Ada: she stays on",
        "does not work any more",
    ] {
        assert!(done.contains(part), "{part}: {done}");
    }

    let shut = said(&restored(&HouseholdRestored {
        household_shut: Some("It stays stopped.".to_owned()),
        ..HouseholdRestored::default()
    }));
    assert_eq!(shut, "It stays stopped.");
}

#[test]
fn what_still_stands_of_the_last_restore_is_said_of_the_household() {
    let after = said(&standing(Some(&HouseholdAfterRestore {
        at: Instant::from_seconds(1_800_000_000),
        kept_out: two(),
        invite_again: Vec::new(),
        untold: Some("Not all could be told.".to_owned()),
    })));
    assert!(after.starts_with("Since the restore of"), "{after}");
    assert!(after.contains("Cas is switched off"), "{after}");
    assert!(after.ends_with("Not all could be told."), "{after}");
}
