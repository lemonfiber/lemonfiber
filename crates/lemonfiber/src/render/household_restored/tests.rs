use lemonfiber_core::app::putting_back::Noted;
use lemonfiber_core::app::Outcome;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{
    Choice, ComesBack, HouseholdAfterRestore, HouseholdChoice, HouseholdForetold,
    HouseholdRestored, HouseholdShut, HouseholdToldBy, KeptOut, KeptOutHow, RoleEnded, StuckIn,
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
            why: None,
        },
        KeptOut {
            name: "Cas".to_owned(),
            how: KeptOutHow::SwitchedOff,
            again: Some("lemonfiber reissue Cas".to_owned()),
            why: Some("nobody could try it".to_owned()),
        },
    ]
}

/// Fay, who does not come back as an administrator.
fn ended() -> Vec<RoleEnded> {
    vec![RoleEnded {
        name: "Fay".to_owned(),
        kept_out: false,
    }]
}

/// Two who could not be kept out.
fn two_stuck() -> Vec<StuckIn> {
    let one = |name: &str| StuckIn {
        name: name.to_owned(),
        why: "it refused".to_owned(),
    };
    vec![one("Bea"), one("Cas")]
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
            administrator: Some("It may stay stopped".to_owned()),
            untried: Some("Everybody comes back switched off".to_owned()),
        })))
    };
    let asked = before(HouseholdToldBy::Asked, &["Bea"], None);
    assert!(asked.contains("first asked who is in the household now"));
    assert!(asked.contains("removed again: Bea."), "{asked}");
    assert!(asked.contains("It may stay stopped."), "{asked}");
    assert!(asked.contains("comes back switched off."), "{asked}");
    assert!(asked.contains("the password they had when"), "{asked}");
    let noted = before(HouseholdToldBy::Untold, &[], Some("nobody can say"));
    assert!(noted.contains("only whom lemonfiber removed itself"));
    for said in [&asked, &noted] {
        assert!(
            said.contains("until you have said yes to everybody"),
            "{said}"
        );
    }
    assert!(noted.contains("because nobody can say."), "{noted}");
}

#[test]
fn what_a_restore_did_for_the_household_is_said_with_what_to_do() {
    let done = said(&restored(&HouseholdRestored {
        kept_out: two(),
        invite_again: vec!["Dirk".to_owned()],
        role_ended: ended(),
        household_untold: Some("Not all could be told.".to_owned()),
        household_noted: vec![Noted {
            target: "Ada".to_owned(),
            because: "she stays on".to_owned(),
        }],
        ..HouseholdRestored::default()
    }));
    for part in [
        "Bea was removed again",
        "Cas is switched off, because nobody could try it. For a new way in: lemonfiber reissue Cas",
        "invite them again: Dirk.",
        "do not come back as administrators: Fay.",
        "Not all could be told.",
        "Ada: she stays on",
        "does not work any more",
        "may not remember every change",
    ] {
        assert!(done.contains(part), "{part}: {done}");
    }

    let shut = said(&restored(&HouseholdRestored {
        household_shut: Some(HouseholdShut {
            why: "It stays stopped".to_owned(),
            remedy: "Run lemonfiber up".to_owned(),
            stuck: two_stuck(),
        }),
        ..HouseholdRestored::default()
    }));
    assert!(
        shut.starts_with("It stays stopped. Bea: it refused Cas: it refused"),
        "{shut}"
    );
    assert!(shut.ends_with("Run lemonfiber up."), "{shut}");
}

#[test]
fn what_still_stands_of_the_last_restore_is_said_of_the_household() {
    let after = said(&standing(Some(&HouseholdAfterRestore {
        at: Instant::from_seconds(1_800_000_000),
        kept_out: two(),
        invite_again: Vec::new(),
        role_ended: ended(),
        untold: Some("Not all could be told.".to_owned()),
        older_password: vec!["Ada".to_owned(), "Eva".to_owned()],
        older_password_untold: Some("there may be more".to_owned()),
        back: Vec::new(),
        stuck: two_stuck(),
    })));
    assert!(after.starts_with("Since the restore of"), "{after}");
    assert!(after.contains("Cas is switched off"), "{after}");
    assert!(after.contains("as administrators: Fay."), "{after}");
    assert!(after.contains("Not all could be told."), "{after}");
    assert!(after.contains("could not be kept out: Bea"), "{after}");
    assert!(
        after.contains("does, for: Ada, Eva. For a new one"),
        "{after}"
    );
    assert!(after.contains("there may be more."), "{after}");
}

/// Who comes back is named, with that nobody can sign in before the yes and what keeps one out.
#[test]
fn who_comes_back_is_named_with_that_nobody_can_sign_in_yet() {
    let one = |name: &str, administers| ComesBack {
        name: name.to_owned(),
        administers,
        may_keep_out: !administers,
    };
    let said = said(&restored(&HouseholdRestored {
        household_back: vec![one("Ada", true), one("Bea", false)],
        ..HouseholdRestored::default()
    }));
    for part in [
        "come back: Ada administers the media server Bea",
        "before you say yes to them with lemonfiber household agree",
        "household keep-out <name>",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn a_choice_says_what_follows_and_what_goes_ahead() {
    let made = |choice, done| {
        let all = vec![ComesBack {
            name: "Bea".to_owned(),
            administers: false,
            may_keep_out: true,
        }];
        let is_all = choice == Choice::Agree;
        said(&crate::render::shaped(&Outcome::HouseholdChoice(
            HouseholdChoice {
                rehearsed: false,
                name: (!is_all).then(|| "Bea".to_owned()),
                names: if is_all { all } else { Vec::new() },
                kept_out: if is_all { two() } else { Vec::new() },
                role_ended: if is_all { ended() } else { Vec::new() },
                choice,
                done,
                said: "It follows".to_owned(),
                offer: "00000000".to_owned(),
                next: "lemonfiber up".to_owned(),
            },
        )))
    };
    let asked = made(Choice::KeepOut, false);
    assert!(asked.starts_with("It follows. Nothing has been changed."));
    assert!(
        asked.contains("household keep-out Bea --offer 00000000"),
        "{asked}"
    );
    let done = made(Choice::KeepOut, true);
    assert!(
        done.ends_with("Bea is kept out. Run lemonfiber up to go on."),
        "{done}"
    );
    let asked = made(Choice::Agree, false);
    assert!(
        asked.starts_with("These accounts come back: Bea These do not come back: Bea was removed"),
        "{asked}"
    );
    assert!(
        asked.contains("Cas is switched off, because nobody could try it. For a new way in"),
        "{asked}"
    );
    assert!(asked.contains("as administrators: Fay."), "{asked}");
    assert!(
        asked.contains("household agree --offer 00000000"),
        "{asked}"
    );
    let done = made(Choice::Agree, true);
    assert!(done.contains("They come back. Run lemonfiber up"), "{done}");
}
