use lemonfiber_core::plugin::access::Kind;
use lemonfiber_core::plugin::{Access, Common, Installs};

use super::super::installs;
use super::super::tests::{install, moving, recorded};

/// A kind of access no surface has a word for.
const UNTAUGHT: &str = "a-kind-nobody-taught";

/// One access of `kind`, saying `said`.
fn access(kind: &str, said: &str) -> Access {
    Access {
        service: "komga".to_owned(),
        kind: kind.to_owned(),
        to: None,
        said: said.to_owned(),
        while_on: None,
        before: None,
    }
}

/// The page of an update that gives `gets` and takes `loses`.
fn updating(done: bool, gets: Vec<Access>, loses: Vec<Access>) -> String {
    let mut report = moving(done, None, None);
    if let Some(update) = report.update.as_mut() {
        update.install.gets = gets;
        update.install.loses = loses;
    }
    installs(&report).text()
}

/// The page of an install that gives `gets`.
fn installing(done: bool, gets: Vec<Access>) -> String {
    let mut one = install(recorded("komga", None), done);
    one.gets = gets;
    let report = Installs {
        update: None,
        install: Some(Box::new(one)),
        ..moving(done, None, None)
    };
    installs(&report).text()
}

#[test]
fn what_a_service_newly_gets_at_is_said_before_and_after() {
    let library = || vec![access(Kind::LibraryRead.name(), "read your library")];
    let line = "komga would read your library";
    let before = updating(false, library(), Vec::new());
    assert!(before.contains("What it would be able to do that it cannot now:"));
    assert!(before.contains(line), "{before}");
    let after = updating(true, library(), Vec::new());
    assert!(after.contains("What it can do now that it could not before:"));
    assert!(after.contains("komga can read your library"), "{after}");
    assert!(installing(false, library()).contains(line));
    assert!(installing(true, library()).contains("komga can read your library"));
}

#[test]
fn a_kind_of_access_nobody_taught_the_terminal_stands_out_all_the_same() {
    let untaught = || vec![access(UNTAUGHT, "do something new")];
    for said in [
        updating(false, untaught(), Vec::new()),
        installing(false, untaught()),
    ] {
        assert!(said.contains("komga would do something new"), "{said}");
    }
}

#[test]
fn what_an_update_takes_away_is_said() {
    let lost = || vec![access(Kind::LibraryRead.name(), "read your library")];
    let before = updating(false, Vec::new(), lost());
    assert!(
        before.contains("komga would no longer read your library"),
        "{before}"
    );
    let after = updating(true, Vec::new(), lost());
    assert!(
        after.contains("komga can no longer read your library"),
        "{after}"
    );
}

#[test]
fn a_destination_that_moves_is_said_beside_what_was_said_before() {
    let moved = Access {
        before: Some("one.example.invalid".to_owned()),
        ..access(
            Kind::Internet.name(),
            "reach the internet: two.example.invalid",
        )
    };
    let said = updating(false, vec![moved], Vec::new());
    assert!(
        said.contains(
            "komga would reach the internet: two.example.invalid\n        before: one.example.invalid"
        ),
        "{said}"
    );
}

#[test]
fn nothing_is_said_where_no_access_changes() {
    let said = updating(false, Vec::new(), Vec::new());
    assert!(!said.contains("able to do"), "{said}");
}

#[test]
fn a_device_is_left_to_its_own_section_on_an_install_and_named_as_new_on_an_update() {
    let device = || {
        vec![access(
            Kind::Device.name(),
            "use the /dev/dri device of this machine",
        )]
    };
    let line = "komga would use the /dev/dri device";
    assert!(!installing(false, device()).contains(line));
    assert!(updating(false, device(), Vec::new()).contains(line));
}

#[test]
fn an_authors_words_cannot_redraw_the_line() {
    let said = installing(false, vec![access(UNTAUGHT, "reach \u{1b}[2Ka host")]);
    assert!(said.contains("komga would reach [2Ka host"), "{said}");
}

#[test]
fn what_nearly_every_service_gets_at_is_said_once_with_their_names() {
    let mut one = install(recorded("komga", None), false);
    one.common = vec![Common {
        kind: Kind::HouseholdDevices.name().to_owned(),
        services: vec!["komga".to_owned(), "komga-sidecar".to_owned()],
        said: "can reach the other devices in your home".to_owned(),
    }];
    let report = Installs {
        update: None,
        install: Some(Box::new(one)),
        ..moving(false, None, None)
    };
    let said = installs(&report).text();
    let line = "komga, komga-sidecar can reach the other devices in your home.";
    assert_eq!(said.matches(line).count(), 1, "{said}");
}
