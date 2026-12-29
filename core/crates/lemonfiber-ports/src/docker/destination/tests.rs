use super::Destination;
use crate::docker::Failure;
use lemonfiber_error::withheld::without_credentials;

fn refusal(endpoint: &str) -> Option<(String, String)> {
    match Destination::within(endpoint) {
        Err(Failure::Misshapen { endpoint, why }) => Some((endpoint, why)),
        _ => None,
    }
}

fn why(endpoint: &str) -> Option<String> {
    refusal(endpoint).map(|(_, why)| why)
}

#[test]
fn a_user_a_host_and_a_port_are_each_read_apart() {
    let cases = [
        ("ssh://nas.local", None, "nas.local", None),
        ("ssh://media@nas.local", Some("media"), "nas.local", None),
        (
            "ssh://media@nas.local:2222",
            Some("media"),
            "nas.local",
            Some(2222),
        ),
        ("ssh://nas_box:22/", None, "nas_box", Some(22)),
        ("ssh://ana@192.168.1.20", Some("ana"), "192.168.1.20", None),
        (
            "ssh://ana@[fe80::1]:2200",
            Some("ana"),
            "fe80::1",
            Some(2200),
        ),
        ("ssh://[::1]", None, "::1", None),
    ];
    for (endpoint, user, host, port) in cases {
        let read = Destination::within(endpoint);
        let expected = Destination {
            user: user.map(str::to_owned),
            host: host.to_owned(),
            port,
        };
        assert!(
            matches!(&read, Ok(destination) if *destination == expected),
            "{endpoint}: {read:?}"
        );
    }
}

#[test]
fn a_user_or_host_that_ssh_could_read_as_an_option_is_refused_by_name() {
    let cases = [
        ("ssh://-oProxyCommand=touch", "its host begins with -"),
        ("ssh://-oProxyCommand=x@nas.local", "its user begins with -"),
        ("ssh://[-1]", "its host begins with -"),
    ];
    for (endpoint, expected) in cases {
        assert_eq!(why(endpoint).as_deref(), Some(expected), "{endpoint}");
    }
}

#[test]
fn whitespace_control_characters_and_anything_else_outside_a_destination_are_refused_by_name() {
    let cases = [
        ("ssh://nas local", "its host holds whitespace"),
        ("ssh://me dia@nas", "its user holds whitespace"),
        ("ssh://nas\u{a0}local", "its host holds whitespace"),
        ("ssh://nas\u{7}local", "its host holds a control character"),
        ("ssh://me\tdia@nas", "its user holds whitespace"),
        ("ssh://me\u{1b}@nas", "its user holds a control character"),
        (
            "ssh://nas;reboot",
            "its host holds ';', which an ssh destination does not allow",
        ),
        (
            "ssh://me$(id)@nas",
            "its user holds '$', which an ssh destination does not allow",
        ),
        (
            "ssh://na%73",
            "its host holds '%', which an ssh destination does not allow",
        ),
        (
            "ssh://nás",
            "its host holds 'á', which an ssh destination does not allow",
        ),
        (
            "ssh://a@b@nas",
            "its host holds '@', which an ssh destination does not allow",
        ),
        (
            "ssh://[fe80::1",
            "its host holds '[', which an ssh destination does not allow",
        ),
        (
            "ssh://[fe80::g]",
            "its host holds 'g', which an ssh destination does not allow",
        ),
        (
            "ssh://[::1]x",
            "its host holds 'x', which an ssh destination does not allow",
        ),
        (
            "ssh://fe80::1",
            "its host holds ':', which an ssh destination does not allow",
        ),
        ("ssh://", "its host is empty"),
        ("ssh://@nas", "its user is empty"),
        ("ssh://media@:22", "its host is empty"),
        ("nas.local", "it does not begin with ssh://"),
    ];
    for (endpoint, expected) in cases {
        assert_eq!(why(endpoint).as_deref(), Some(expected), "{endpoint:?}");
    }
}

#[test]
fn a_port_is_a_number_from_one_to_the_last_port() {
    for endpoint in [
        "ssh://nas:",
        "ssh://nas:0",
        "ssh://nas:65536",
        "ssh://nas:+22",
        "ssh://nas:22a",
        "ssh://nas:-p",
        "ssh://[::1]:",
    ] {
        assert_eq!(
            why(endpoint).as_deref(),
            Some("its port is not a number from 1 to 65535"),
            "{endpoint}"
        );
    }
    assert!(matches!(
        Destination::within("ssh://nas:65535"),
        Ok(Destination {
            port: Some(65535),
            ..
        })
    ));
}

#[test]
fn nothing_after_the_host_is_taken_and_an_endpoint_carrying_it_is_refused() {
    let cases = [
        (
            "ssh://nas/var/run/docker.sock",
            "it carries a path after the host",
        ),
        ("ssh://nas//", "it carries a path after the host"),
        ("ssh://nas?socket=/x", "it carries a query after the host"),
        ("ssh://nas/?x", "it carries a query after the host"),
        ("ssh://nas?", "it carries a query after the host"),
        ("ssh://nas#frag", "it carries a fragment after the host"),
        ("ssh://nas/#frag", "it carries a fragment after the host"),
    ];
    for (endpoint, expected) in cases {
        assert_eq!(
            refusal(endpoint),
            Some((without_credentials(endpoint), expected.to_owned()))
        );
    }
}

#[test]
fn a_password_is_refused_and_never_repeated() {
    let (endpoint, why) = refusal("ssh://media:hunter2@nas.local").unwrap_or_default();
    assert_eq!(why, "it carries a password, and ssh takes none");
    assert!(!endpoint.contains("hunter2"), "{endpoint}");
    assert!(endpoint.contains("nas.local"), "{endpoint}");
}
