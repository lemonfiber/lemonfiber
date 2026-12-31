use lemonfiber_core::model::{
    AdministratorReset, DeviceShutOut, InvitationEntry, OncePassword, ResetSignedOut, ShutOutBy,
    SignedOutHow, SignedOutOf,
};

use super::{administrator, code, link, signed_out, Lines};

/// What `written` puts on the screen.
fn shown(written: impl FnOnce(&mut Lines)) -> String {
    let mut lines = Lines::default();
    written(&mut lines);
    lines.text()
}

/// The request service, left with `how`.
fn requests(how: SignedOutHow) -> Vec<ResetSignedOut> {
    vec![ResetSignedOut {
        place: SignedOutOf::RequestService,
        how,
        said: "The request service was asked.".to_owned(),
    }]
}

#[test]
fn a_link_whose_page_is_not_encrypted_says_so() {
    let entry = |encrypted| InvitationEntry {
        link: Some("http://house.local:5056/invitation/a".to_owned()),
        encrypted: Some(encrypted),
        ..InvitationEntry::default()
    };
    let open = shown(|lines| link(lines, &entry(false)));
    assert!(open.contains("http://house.local:5056/invitation/a"));
    assert!(open.contains("not encrypted"), "{open}");
    let closed = shown(|lines| link(lines, &entry(true)));
    assert!(!closed.contains("not encrypted"), "{closed}");
    assert_eq!(shown(|lines| link(lines, &InvitationEntry::default())), "");
}

/// Said with a link and on a rehearsal, which has none yet.
#[test]
fn a_page_that_could_not_be_checked_says_so() {
    for given in [
        Some("http://house.local:5056/invitation/a".to_owned()),
        None,
    ] {
        let entry = |reach_unknown| InvitationEntry {
            link: given.clone(),
            reach_unknown,
            ..InvitationEntry::default()
        };
        let unknown = shown(|lines| link(lines, &entry(true)));
        assert!(unknown.contains("could not be checked"), "{unknown}");
        assert!(unknown.contains("lemonfiber seed"), "{unknown}");
        let known = shown(|lines| link(lines, &entry(false)));
        assert!(!known.contains("could not be checked"), "{known}");
    }
}

#[test]
fn a_one_time_code_is_shown_in_two_groups_and_a_rehearsal_shows_none() {
    let given = InvitationEntry {
        with_code: true,
        code: Some("bcdfghjkmn".to_owned()),
        ..InvitationEntry::default()
    };
    assert!(shown(|lines| code(lines, &given)).contains("bcdfg hjkmn"));
    let undivided = InvitationEntry {
        code: Some("\u{e9}".to_owned()),
        ..given.clone()
    };
    assert!(shown(|lines| code(lines, &undivided)).contains("\u{e9}"));
    let rehearsed = InvitationEntry {
        code: None,
        ..given
    };
    assert!(shown(|lines| code(lines, &rehearsed)).contains("would be given"));
    assert_eq!(shown(|lines| code(lines, &InvitationEntry::default())), "");
}

#[test]
fn a_lost_device_is_told_the_command_that_ends_it() {
    let said =
        |how, rehearsed| shown(|lines| signed_out(lines, "ana", (&requests(how), rehearsed)));
    for how in [SignedOutHow::StillSignedIn, SignedOutHow::NotKnown] {
        assert!(said(how, false).contains("lemonfiber reissue ana --lost"));
    }
    for how in [SignedOutHow::SignedOut, SignedOutHow::NotKnown] {
        assert!(said(how, true).contains("To go ahead: lemonfiber reissue ana --lost --confirm"));
    }
    assert!(!said(SignedOutHow::SignedOut, false).contains("--lost"));
    assert_eq!(shown(|lines| signed_out(lines, "ana", (&[], false))), "");
    let two = [
        requests(SignedOutHow::SignedOut),
        requests(SignedOutHow::SignedOut),
    ]
    .concat();
    let both = shown(|lines| signed_out(lines, "ana", (&two, false)));
    assert_eq!(both.matches("The request service was asked.").count(), 2);
}

#[test]
fn an_administrators_new_password_is_shown_with_what_to_do_with_it() {
    let given = lemonfiber_fixtures::passwords::a_password();
    let report = AdministratorReset {
        name: "sam".to_owned(),
        password: Some(OncePassword::shown(&given)),
        restored: true,
        signed_out: Vec::new(),
        rehearsed: false,
    };
    let outcome = lemonfiber_core::app::Outcome::AdministratorReset(report.clone());
    let told = super::super::offered(&outcome).text();
    assert!(told.contains(&given) && told.contains("change it at the media server"));
    assert!(told.contains("an administrator again"), "{told}");
    let rehearsed = AdministratorReset {
        password: None,
        restored: false,
        rehearsed: true,
        ..report
    };
    let told = administrator(&rehearsed).text();
    assert!(told.contains("Nothing was changed"), "{told}");
    assert!(!told.contains("administrator again"), "{told}");
}

/// A lost device kept out says why there is no new way in and what was done, and a reading says
/// first that nothing was.
#[test]
fn a_lost_device_kept_out_says_why_and_what_was_done() {
    let report = |rehearsed| {
        let outcome = lemonfiber_core::app::Outcome::DeviceShutOut(DeviceShutOut {
            name: "ana".to_owned(),
            why: "nothing serves the page".to_owned(),
            does: ShutOutBy::SwitchOff,
            said: "The account is switched off.".to_owned(),
            rehearsed,
            offer: None,
        });
        super::super::offered(&outcome).text()
    };

    for rehearsed in [true, false] {
        let said = report(rehearsed);
        assert!(said.contains("nothing serves the page"), "{said}");
        assert!(said.contains("The account is switched off."), "{said}");
        assert_eq!(said.contains("Nothing was changed"), rehearsed, "{said}");
    }
}
