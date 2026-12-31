use lemonfiber_core::model::{
    ConnectedServer, ConnectionFolder, ConnectionLeaving, ConnectionLeft, ConnectionMaking,
    ConnectionPerson, ConnectionReport, ConnectionStanding, FolderSight,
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
        ],
        reads: Vec::new(),
        folders: Vec::new(),
        replaces: None,
        meanwhile: None,
        starts_over: None,
        guessing: None,
        guessing_said: None,
        code: None,
        code_ends: None,
        agreement: None,
        leaving: None,
        unwired: 0,
    }
}

fn said(report: &ConnectionReport) -> String {
    connection(report).text()
}

#[test]
fn an_offer_names_everything_made_there_what_guessing_meets_and_how_to_agree() {
    let said = said(&ConnectionReport {
        guessing: Some(Guessing::LocksNone),
        guessing_said: Some("Use long passwords there.".to_owned()),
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
        code_ends: Some(lemonfiber_core::instant::Instant::from_seconds(
            1_798_000_000,
        )),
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

#[test]
fn an_offer_says_what_is_asked_there_about_the_media_folders() {
    let said = said(&ConnectionReport {
        reads: vec!["the names and folders of every library".to_owned()],
        ..report(ConnectionStanding::Offered)
    });

    assert!(said.contains("What lemonfiber asks there"), "{said}");
    assert!(
        said.contains("  the names and folders of every library"),
        "{said}"
    );
}

/// Only a folder the server was asked about and does not see reads as not seen.
#[test]
fn each_folder_says_which_of_the_four_it_is() {
    let folder = |seen, libraries: &[&str]| ConnectionFolder {
        path: "/srv/media/movies".to_owned(),
        there: "/media/movies".to_owned(),
        seen,
        libraries: libraries.iter().map(|name| (*name).to_owned()).collect(),
        compared_exactly: true,
    };
    for (one, part, unseen) in [
        (
            folder(FolderSight::Seen, &["Films"]),
            "read by Films",
            false,
        ),
        (folder(FolderSight::Seen, &[]), "compared exactly", false),
        (
            folder(FolderSight::NotSeen, &[]),
            "at /media/movies. If it knows",
            true,
        ),
        (folder(FolderSight::Empty, &[]), "no file yet", false),
        (folder(FolderSight::NotAsked, &[]), "was not asked", false),
    ] {
        let said = said(&ConnectionReport {
            folders: vec![one],
            ..report(ConnectionStanding::Connected)
        });
        assert!(said.contains(part), "{said}");
        assert_eq!(said.contains("does not see"), unseen, "{said}");
    }
}

fn leaving() -> ConnectionLeaving {
    let person = |name: &str, stays| ConnectionPerson {
        name: name.to_owned(),
        stays,
    };
    ConnectionLeaving {
        account: Some("lemonfiber-a1b2c3".to_owned()),
        keys: vec!["gate-a1b2c3".to_owned()],
        people: vec![person("ana", true), person("bo", false)],
        forgets: false,
        left: Vec::new(),
    }
}

#[test]
fn leaving_lists_what_goes_and_who_stays_before_it_is_agreed_to() {
    let said = said(&ConnectionReport {
        agreement: Some("00ff".to_owned()),
        leaving: Some(leaving()),
        ..report(ConnectionStanding::Leaving)
    });

    for part in [
        "is still connected",
        "the key gate-a1b2c3",
        "the account of bo",
        "its own account, lemonfiber-a1b2c3",
        "keep their account there: ana",
        "own log keeps its lines",
        "--offer 00ff",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn what_is_there_still_is_named_with_why() {
    let left = ConnectionLeaving {
        forgets: true,
        left: vec![ConnectionLeft {
            what: "gate-a1b2c3".to_owned(),
            why: "the server did not answer".to_owned(),
        }],
        ..leaving()
    };
    let gone = said(&ConnectionReport {
        server: None,
        leaving: Some(left.clone()),
        ..report(ConnectionStanding::None)
    });
    assert!(gone.contains("no longer connected"), "{gone}");
    assert!(
        gone.contains("Still there: gate-a1b2c3. the server did not answer"),
        "{gone}"
    );

    let offered = said(&ConnectionReport {
        agreement: Some("00ff".to_owned()),
        leaving: Some(ConnectionLeaving {
            left: Vec::new(),
            ..left
        }),
        ..report(ConnectionStanding::Leaving)
    });
    assert!(offered.contains("all of this stays there"), "{offered}");
}

#[test]
fn the_offer_names_the_server_that_stops_being_used() {
    let said = said(&ConnectionReport {
        replaces: Some("Jukebox".to_owned()),
        meanwhile: Some("Nobody can watch until it lets lemonfiber in.".to_owned()),
        ..report(ConnectionStanding::Offered)
    });

    assert!(
        said.contains("Jukebox, which lemonfiber runs, stops being used"),
        "{said}"
    );
    assert!(said.contains("Nobody can watch"), "{said}");
}

#[test]
fn what_nobody_can_do_meanwhile_is_said_on_the_way_back_too() {
    let meanwhile = || Some("Nobody can watch until it answers.".to_owned());
    let offered = said(&ConnectionReport {
        agreement: Some("00ff".to_owned()),
        leaving: Some(leaving()),
        meanwhile: meanwhile(),
        ..report(ConnectionStanding::Leaving)
    });
    let going = said(&ConnectionReport {
        meanwhile: meanwhile(),
        ..report(ConnectionStanding::Returning)
    });
    for said in [offered, going] {
        assert!(said.contains("Nobody can watch until it answers"), "{said}");
    }
}

#[test]
fn leaving_one_that_never_let_lemonfiber_in_says_nothing_was_made() {
    let said = said(&ConnectionReport {
        agreement: Some("00ff".to_owned()),
        leaving: Some(ConnectionLeaving {
            account: None,
            keys: Vec::new(),
            people: Vec::new(),
            ..leaving()
        }),
        ..report(ConnectionStanding::Leaving)
    });

    assert!(said.contains("Nothing was made there"), "{said}");
    assert!(!said.contains("own log"), "{said}");
}

#[test]
fn an_offer_that_makes_the_request_service_start_over_says_so_and_asks_apart_for_it() {
    let offered = |over: Option<&str>| {
        said(&ConnectionReport {
            starts_over: over.map(str::to_owned),
            agreement: Some("00ff".to_owned()),
            ..report(ConnectionStanding::Offered)
        })
    };

    let over = offered(Some("Requests"));
    for part in [
        "Requests starts over: every request, everybody it knows and the settings",
        "makes a backup first",
        "--offer 00ff --agree-start-over",
    ] {
        assert!(over.contains(part), "{part}: {over}");
    }
    let whole = offered(None);
    assert!(
        !whole.contains("starts over") && !whole.contains("--agree"),
        "{whole}"
    );
}
