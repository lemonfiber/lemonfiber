use super::{connect, first_of, host_of, look_up};

#[test]
fn the_host_and_the_port_are_the_ones_the_service_is_asked_at() {
    assert_eq!(host_of("https://ifconfig.me"), Some(("ifconfig.me", 443)));
    assert_eq!(
        host_of("http://echo.example/ip"),
        Some(("echo.example", 80))
    );
    assert_eq!(
        host_of("https://echo.example:8443?plain"),
        Some(("echo.example", 8443))
    );
    for unread in ["ifconfig.me", "https://", "https://echo.example:none/"] {
        assert_eq!(host_of(unread), None, "{unread}");
    }
}

#[test]
fn the_first_address_of_each_family_is_taken_and_none_written_as_the_other() {
    let four = first_of("34.160.111.145  STREAM ifconfig.me\n34.160.111.145  DGRAM  \n");
    assert_eq!(
        four.map(|one| one.to_string()).as_deref(),
        Some("34.160.111.145")
    );
    let six = first_of("2600:1901:0:b2bd::  STREAM ifconfig.me\n");
    assert!(six.is_some_and(|one| one.is_ipv6()));
    assert_eq!(
        first_of("::ffff:34.160.111.145  STREAM ifconfig.me\n"),
        None
    );
    assert_eq!(first_of(""), None);
    assert_eq!(first_of("getent: not found"), None);
}

#[test]
fn a_connection_is_made_by_address_and_bounded() {
    let made = first_of("34.160.111.145").map(|address| connect(address, 443).join(" "));
    assert_eq!(made.as_deref(), Some("nc -z -w 2 34.160.111.145 443"));
    assert_eq!(
        look_up("ahostsv4", "ifconfig.me").join(" "),
        "getent ahostsv4 ifconfig.me"
    );
}
