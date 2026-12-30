//! What connecting a media server the operator runs means over the web.
//!
//! The yes is the offer the reading printed. A sign-in there names both halves or neither,
//! and its password is one of that server's, never the operator's own.

use lemonfiber_api::actions::{answering, named, Answering, Arguments, Handed, Refused};
use lemonfiber_core::app::{Command, Connecting, Leaving, Linking, Owning, SigningIn};

fn owning(owning: Owning) -> Command {
    Command::Wiring(Linking::Own(owning))
}

fn signing_in(name: Option<&str>, password: Option<&str>) -> Arguments {
    Arguments {
        name: name.map(str::to_owned),
        server_password: password.map(|password| Handed(password.to_owned())),
        ..Arguments::default()
    }
}

#[test]
fn a_connection_carries_the_address_as_given_and_the_offer_it_answers() {
    let given = Arguments {
        address: Some("https://films.example.org/home".to_owned()),
        offer: Some("a1b2c3-00".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        named("media-server-connect", given),
        Ok(owning(Owning::Connect(Connecting {
            address: "https://films.example.org/home".to_owned(),
            household: None,
            certificate: None,
            agreement: Some("a1b2c3-00".to_owned()),
            agree_start_over: false,
        })))
    );
}

#[test]
fn a_connection_without_an_address_is_refused_and_a_bare_confirm_is_no_yes() {
    assert_eq!(
        named("media-server-connect", Arguments::default()),
        Err(Refused::Missing {
            action: "media-server-connect".to_owned(),
            argument: "address".to_owned(),
        })
    );
    let given = Arguments {
        address: Some("https://films.example.org".to_owned()),
        confirm: true,
        ..Arguments::default()
    };
    assert_eq!(
        named("media-server-connect", given),
        Err(Refused::Unwanted {
            action: "media-server-connect".to_owned(),
            argument: "confirm".to_owned(),
        })
    );
}

#[test]
fn a_sign_in_there_names_both_halves_or_neither() {
    let asked = |name, password| named("media-server-let-in", signing_in(name, password));
    let missing = |argument: &str| {
        Err(Refused::Missing {
            action: "media-server-let-in".to_owned(),
            argument: argument.to_owned(),
        })
    };

    assert_eq!(asked(None, None), Ok(owning(Owning::LetIn(None))));
    assert_eq!(
        asked(Some("ana"), Some("theirs")),
        Ok(owning(Owning::LetIn(Some(SigningIn {
            name: "ana".to_owned(),
            password: "theirs".to_owned(),
        }))))
    );
    assert_eq!(asked(Some("ana"), None), missing("server_password"));
    assert_eq!(asked(None, Some("theirs")), missing("name"));
}

/// Agreeing that the request service starts over is said by its own argument, and by no other.
#[test]
fn agreeing_to_a_start_over_is_carried_by_connecting_and_leaving_alone() {
    let given = |agree| Arguments {
        address: Some("http://192.168.1.20:8096".to_owned()),
        agree_start_over: Some(agree),
        ..Arguments::default()
    };
    for agree in [true, false] {
        let command = named("media-server-connect", given(agree));
        assert!(matches!(
            command,
            Ok(Command::Wiring(Linking::Own(Owning::Connect(one)))) if one.agree_start_over == agree
        ));
        let left = named(
            "media-server-disconnect",
            Arguments {
                address: None,
                ..given(agree)
            },
        );
        assert!(matches!(
            left,
            Ok(Command::Wiring(Linking::Own(Owning::Disconnect(one)))) if one.agree_start_over == agree
        ));
    }
    assert_eq!(
        named("media-server-address", given(true)),
        Err(Refused::Unwanted {
            action: "media-server-address".to_owned(),
            argument: "agree_start_over".to_owned(),
        })
    );
    let misnamed = serde_json::from_value::<Arguments>(serde_json::json!({
        "address": "http://192.168.1.20:8096", "starts_over": true,
    }));
    assert!(misnamed.is_err());
}

#[test]
fn a_folder_carries_its_path_as_given_and_is_refused_without_one() {
    let given = |path: Option<&str>| Arguments {
        folder_there: path.map(str::to_owned),
        ..Arguments::default()
    };
    assert_eq!(
        named("media-server-folder", given(Some(r"D:\Media"))),
        Ok(owning(Owning::Folder(r"D:\Media".to_owned())))
    );
    for path in [None, Some("")] {
        assert_eq!(
            named("media-server-folder", given(path)),
            Err(Refused::Missing {
                action: "media-server-folder".to_owned(),
                argument: "folder_there".to_owned(),
            })
        );
    }
}

#[test]
fn only_the_reading_is_answered_on_the_spot() {
    assert_eq!(answering(&owning(Owning::Read)), Answering::Now);
    for asked in [Owning::LetIn(None), Owning::Disconnect(Leaving::default())] {
        assert_eq!(answering(&owning(asked)), Answering::Later);
    }
}
