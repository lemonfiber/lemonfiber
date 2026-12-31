use clap::Parser as _;
use lemonfiber::cli::{Cli, Request};
use lemonfiber_core::app::{Command, Settling};

fn translated(args: &[&str]) -> Option<Command> {
    match Cli::try_parse_from(args).ok()?.command? {
        Request::Settings { change } => Some(super::settings(change, &|_| Vec::new())),
        _ => None,
    }
}

#[test]
fn the_bare_word_reads_and_the_two_verbs_under_it_carry_their_offer() {
    assert_eq!(
        translated(&["lemonfiber", "settings"]),
        Some(Command::Settings(Settling::Read))
    );
    assert_eq!(
        translated(&[
            "lemonfiber",
            "settings",
            "set",
            "gluetun:countries=Belgium, France",
            "gluetun:vpn-type=a=b",
            "--offer",
            "1a2b3c4d-5e6f7a8b",
        ]),
        Some(Command::Settings(Settling::Set {
            values: [
                ("gluetun:countries".to_owned(), "Belgium, France".to_owned()),
                ("gluetun:vpn-type".to_owned(), "a=b".to_owned()),
            ]
            .into(),
            secrets: std::collections::BTreeMap::new(),
            agreement: Some("1a2b3c4d-5e6f7a8b".to_owned()),
        }))
    );
    assert_eq!(
        translated(&[
            "lemonfiber",
            "settings",
            "clear",
            "gluetun:countries",
            "gluetun:vpn-type"
        ]),
        Some(Command::Settings(Settling::Clear {
            settings: vec![
                "gluetun:countries".to_owned(),
                "gluetun:vpn-type".to_owned()
            ],
            agreement: None,
        }))
    );
    for refused in [
        &["lemonfiber", "settings", "set"][..],
        &["lemonfiber", "settings", "clear"],
    ] {
        assert_eq!(translated(refused), None, "{refused:?}");
    }
}

/// A value for each of `secrets`, saying which it was read for.
fn read(secrets: &[String]) -> Vec<String> {
    secrets
        .iter()
        .map(|secret| format!("read for {secret}"))
        .collect()
}

/// A secret beside a setting is named without a value, which is read in the order they are
/// named, and only once the offer is answered.
#[test]
fn a_secret_given_with_a_setting_is_read_once_the_offer_is_answered() {
    use lemonfiber_core::app::Entered;
    let given = |offer: &[&str]| {
        let args = [
            &[
                "lemonfiber",
                "settings",
                "set",
                "gluetun:provider=mullvad",
                "gluetun:openvpn-user",
                "gluetun:openvpn-password",
            ],
            offer,
        ]
        .concat();
        match Cli::try_parse_from(args).ok()?.command? {
            Request::Settings { change } => match super::settings(change, &read) {
                Command::Settings(Settling::Set { secrets, .. }) => Some(secrets),
                _ => None,
            },
            _ => None,
        }
    };
    let valued = |value: fn(&str) -> Option<Entered>| {
        ["gluetun:openvpn-password", "gluetun:openvpn-user"]
            .map(|secret| (secret.to_owned(), value(secret)))
            .into()
    };
    assert_eq!(given(&[]), Some(valued(|_| None)));
    assert_eq!(
        given(&["--offer", "1a2b3c4d"]),
        Some(valued(|secret| Some(Entered::new(format!(
            "read for {secret}"
        )))))
    );
}

#[test]
fn a_secret_is_named_as_an_argument_and_its_value_is_read_never_given_as_one() {
    let entered = |args: &[&str]| match Cli::try_parse_from(args).ok()?.command? {
        Request::Settings { change } => Some(super::settings(change, &read)),
        _ => None,
    };
    assert_eq!(
        entered(&["lemonfiber", "settings", "secret", "wireguard:private-key"]),
        Some(Command::Settings(Settling::Secret {
            secret: "wireguard:private-key".to_owned(),
            value: lemonfiber_core::app::Entered::new("read for wireguard:private-key".to_owned()),
        }))
    );
    for refused in [
        &["lemonfiber", "settings", "secret"][..],
        &[
            "lemonfiber",
            "settings",
            "secret",
            "wireguard:private-key",
            "a-value",
        ],
    ] {
        assert_eq!(entered(refused), None, "{refused:?}");
    }
}

/// What stands past the last line asked for is left on it, so the value is refused as one of
/// several lines rather than cut.
#[test]
fn the_values_read_are_one_to_a_line_and_nothing_past_them_is_dropped() {
    for (given, many, read) in [
        ("one\r\ntwo\r\n", 2, vec!["one", "two"]),
        ("one", 1, vec!["one"]),
        ("one\ntwo\nthree\n", 2, vec!["one", "two\nthree"]),
        ("one\n", 2, vec!["one"]),
        ("", 1, vec![""]),
    ] {
        assert_eq!(super::parted(given, many), read, "{given:?}");
    }
}
