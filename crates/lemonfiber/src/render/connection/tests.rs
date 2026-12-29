use lemonfiber_core::model::{
    ConnectedServer, ConnectionMaking, ConnectionReport, ConnectionStanding,
};
use lemonfiber_core::ports::service::Guessing;

use super::connection;

fn report(standing: ConnectionStanding) -> ConnectionReport {
    ConnectionReport {
        rehearsed: false,
        standing,
        server: Some(ConnectedServer {
            name: "Living room".to_owned(),
            version: "10.11.11".to_owned(),
            address: "http://192.168.1.20:8096".to_owned(),
            household: Some("https://films.example.org".to_owned()),
            certificate: Some("0011".to_owned()),
            on_this_machine: true,
        }),
        makes: vec![
            ConnectionMaking::Account {
                name: "lemonfiber-a1b2c3".to_owned(),
            },
            ConnectionMaking::Keys {
                ending: "a1b2c3".to_owned(),
            },
            ConnectionMaking::People,
            ConnectionMaking::Library,
        ],
        guessing: None,
        code: None,
        agreement: None,
        unwired: 0,
    }
}

fn said(report: &ConnectionReport) -> String {
    connection(report).to_string()
}

#[test]
fn an_offer_names_everything_made_there_what_guessing_meets_and_how_to_agree() {
    let said = said(&ConnectionReport {
        guessing: Some(Guessing::LocksNone),
        agreement: Some("a1b2c3-00".to_owned()),
        ..report(ConnectionStanding::Offered)
    });

    for part in [
        "Nothing was changed yet",
        "http://192.168.1.20:8096",
        "https://films.example.org",
        "0011",
        "lemonfiber-a1b2c3",
        "each name ending in a1b2c3",
        "Use long passwords",
        "--offer a1b2c3-00",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("let-in"), "{said}");
}

#[test]
fn a_code_is_shown_with_what_to_do_with_it() {
    let said = said(&ConnectionReport {
        code: Some("482913".to_owned()),
        ..report(ConnectionStanding::Waiting)
    });

    assert!(said.contains("482913") && said.contains("media-server let-in"));
    assert!(!said.contains("--name"), "{said}");
}

#[test]
fn whoever_was_not_let_in_is_told_why_and_both_ways_to_go_on() {
    for (standing, why) in [
        (ConnectionStanding::Waiting, "has not let lemonfiber in"),
        (ConnectionStanding::Lapsed, "not approved in time"),
        (ConnectionStanding::NotTheirs, "did not take that name"),
        (
            ConnectionStanding::NoAdministrator,
            "an administrator's is needed",
        ),
    ] {
        let said = said(&report(standing));
        assert!(said.contains(why), "{said}");
        assert!(said.contains("let-in --name"), "{said}");
    }
}

#[test]
fn a_connected_server_says_what_is_still_to_be_made() {
    let said = said(&ConnectionReport {
        unwired: 2,
        ..report(ConnectionStanding::Connected)
    });

    assert!(said.contains("Living room is connected"), "{said}");
    assert!(said.contains("2 connections beside it"), "{said}");
    assert!(!said.contains("let-in"), "{said}");
}

#[test]
fn none_connected_says_how_one_is() {
    let said = said(&ConnectionReport {
        server: None,
        ..report(ConnectionStanding::None)
    });

    assert!(said.contains("media-server connect <address>"), "{said}");
}

#[test]
fn another_address_is_offered_before_it_is_used() {
    let said = said(&ConnectionReport {
        agreement: Some("00ff".to_owned()),
        ..report(ConnectionStanding::Moving)
    });

    assert!(said.contains("answers at that address too"), "{said}");
    assert!(said.contains("--offer 00ff"), "{said}");
}
