//! A connection to a media server the operator runs, holding everything one can.

/// A server offered with everything a connection's report can hold.
pub(in super::super) fn a_connection() -> lemonfiber_core::model::ConnectionReport {
    use lemonfiber_core::model::{
        ConnectedServer, ConnectionMaking, ConnectionReport, ConnectionStanding,
    };
    ConnectionReport {
        rehearsed: false,
        standing: ConnectionStanding::Offered,
        server: Some(ConnectedServer {
            name: "Living room".to_owned(),
            version: "10.11.11".to_owned(),
            address: "https://192.168.1.20:8920".to_owned(),
            household: Some("https://films.example.org".to_owned()),
            certificate: Some("00112233".to_owned()),
            on_this_machine: false,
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
        reads: vec!["whether that server sees one file".to_owned()],
        folders: vec![lemonfiber_core::model::ConnectionFolder {
            path: "/srv/media/movies".to_owned(),
            there: "/media/movies".to_owned(),
            seen: lemonfiber_core::model::FolderSight::Seen,
            libraries: vec!["Films".to_owned()],
            compared_exactly: true,
        }],
        replaces: Some("Media server".to_owned()),
        meanwhile: Some("Nobody can watch until the owner approves.".to_owned()),
        starts_over: Some("Requests".to_owned()),
        guessing: Some(lemonfiber_core::ports::service::Guessing::LocksNone),
        guessing_said: Some("Use long passwords there.".to_owned()),
        code: Some("482913".to_owned()),
        code_ends: Some(lemonfiber_core::instant::Instant::from_seconds(
            1_798_000_000,
        )),
        agreement: Some("a1b2c3-0123456789abcdef0123456789abcdef".to_owned()),
        leaving: Some(lemonfiber_core::model::ConnectionLeaving {
            account: Some("lemonfiber-a1b2c3".to_owned()),
            keys: vec!["lemonfiber-request-gate-a1b2c3".to_owned()],
            people: vec![lemonfiber_core::model::ConnectionPerson {
                name: "ana".to_owned(),
                stays: true,
            }],
            forgets: false,
            left: vec![lemonfiber_core::model::ConnectionLeft {
                what: "lemonfiber-request-gate-a1b2c3".to_owned(),
                why: "the server did not answer".to_owned(),
            }],
        }),
        unwired: 1,
    }
}
