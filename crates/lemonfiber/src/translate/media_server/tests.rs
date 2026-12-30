use lemonfiber_core::app::{Command, Connecting, Leaving, Linking, Owning, SigningIn};

use super::{media_server, wired, MediaServerCommand, Wired};

fn asked(action: Option<MediaServerCommand>) -> Command {
    media_server(action, &|_| "typed".to_owned())
}

fn owning(owning: Owning) -> Command {
    Command::Wiring(Linking::Own(owning))
}

#[test]
fn naming_nothing_reads_how_it_stands() {
    assert_eq!(asked(None), owning(Owning::Read));
}

#[test]
fn a_connection_carries_what_was_given_and_a_blank_offer_answers_none() {
    let connect = |offer: &str, agree_start_over: bool| {
        asked(Some(MediaServerCommand::Connect {
            address: "http://192.168.1.20:8096".to_owned(),
            household: Some("https://films.example.org".to_owned()),
            certificate: None,
            offer: Some(offer.to_owned()),
            agree_start_over,
        }))
    };
    let carried = |agreement: Option<&str>, agree_start_over: bool| {
        owning(Owning::Connect(Connecting {
            address: "http://192.168.1.20:8096".to_owned(),
            household: Some("https://films.example.org".to_owned()),
            certificate: None,
            agreement: agreement.map(str::to_owned),
            agree_start_over,
        }))
    };

    for agree in [false, true] {
        assert_eq!(
            connect("a1b2c3-00", agree),
            carried(Some("a1b2c3-00"), agree)
        );
    }
    assert_eq!(connect(" ", false), carried(None, false));
}

#[test]
fn a_password_is_asked_for_only_where_somebody_signs_in() {
    assert_eq!(
        asked(Some(MediaServerCommand::LetIn {
            name: Some("ana".to_owned())
        })),
        owning(Owning::LetIn(Some(SigningIn {
            name: "ana".to_owned(),
            password: "typed".to_owned(),
        })))
    );
    let unasked = media_server(Some(MediaServerCommand::LetIn { name: None }), &|_| {
        unreachable!("nobody signs in")
    });
    assert_eq!(unasked, owning(Owning::LetIn(None)));
    assert_eq!(
        asked(Some(MediaServerCommand::Disconnect {
            remove: vec!["ana".to_owned()],
            forget: true,
            agree_start_over: true,
            offer: Some("00".to_owned())
        })),
        owning(Owning::Disconnect(Leaving {
            remove: vec!["ana".to_owned()],
            forget: true,
            agreement: Some("00".to_owned()),
            agree_start_over: true,
        }))
    );
}

#[test]
fn either_word_reaches_the_one_it_names() {
    let typed = |_: &str| String::new();
    assert_eq!(
        wired(Wired::Wiring { fill: None }, &typed),
        Command::Wiring(Linking::Read)
    );
    assert_eq!(
        wired(Wired::MediaServer { action: None }, &typed),
        owning(Owning::Read)
    );
}

#[test]
fn another_address_is_asked_for_as_a_connection_is() {
    assert_eq!(
        asked(Some(MediaServerCommand::Address {
            address: "http://192.168.1.21:8096".to_owned(),
            household: None,
            certificate: Some("0011".to_owned()),
            offer: None,
        })),
        owning(Owning::Move(Connecting {
            address: "http://192.168.1.21:8096".to_owned(),
            household: None,
            certificate: Some("0011".to_owned()),
            agreement: None,
            agree_start_over: false,
        }))
    );
}
