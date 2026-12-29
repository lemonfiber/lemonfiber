use super::{
    console, host_is_here, origin_is_here, Binding, Presented, Token, TOKEN_HEADER, WIDTH,
};
use lemonfiber_fixtures::ports::Chance;

/// The byte every test mints from, chosen because its hex is two of one digit,
/// which makes the token it is written as a repeat rather than a literal.
const EVERY_BYTE: u8 = 0xab;
const AS_HEX: &str = "ab";

/// The token those bytes are written as, built rather than spelled out.
fn written() -> String {
    AS_HEX.repeat(WIDTH)
}

/// Serving this machine and nowhere else.
fn bound() -> Binding {
    Binding::here(8471)
}

/// The same port, offered past this machine.
fn beyond() -> Binding {
    Binding {
        port: 8471,
        beyond: true,
        named: None,
    }
}

/// The source every token test is minted from, answering in full.
fn given() -> Chance {
    Chance::exactly(Some(vec![EVERY_BYTE; WIDTH]))
}

#[test]
fn the_header_is_the_one_both_sides_agreed_on() {
    assert_eq!(TOKEN_HEADER, "X-Lemonfiber-Token");
}

#[test]
fn a_token_is_the_bytes_written_as_hex() {
    assert_eq!(
        Token::mint(&given()).map(|token| token.as_str().to_owned()),
        Some(written())
    );
}

#[test]
fn a_token_is_as_wide_as_the_secret_is_meant_to_be() {
    // Two hex digits a byte. Asserted rather than assumed, because nothing
    // about a short token looks wrong.
    assert_eq!(
        Token::mint(&given()).map(|token| token.as_str().len()),
        Some(WIDTH * 2)
    );
}

#[test]
fn there_is_no_token_when_the_system_will_not_say() {
    assert!(Token::mint(&Chance::exactly(None)).is_none());
}

#[test]
fn there_is_no_token_when_the_system_says_less_than_it_was_asked() {
    let short = Chance::exactly(Some(vec![EVERY_BYTE; WIDTH - 1]));
    assert!(Token::mint(&short).is_none());
}

#[test]
fn a_request_carrying_the_token_is_recognised() {
    assert!(Token::mint(&given()).is_some_and(|token| token.carried_by(Some(&written()))));
}

#[test]
fn a_request_carrying_something_else_is_not() {
    let wrong = written().replace('a', "b");
    assert!(!Token::mint(&given()).is_some_and(|token| token.carried_by(Some(&wrong))));
}

#[test]
fn a_request_carrying_a_prefix_is_not() {
    // One byte's worth of the token, which every longer one begins with.
    assert!(!Token::mint(&given()).is_some_and(|token| token.carried_by(Some(AS_HEX))));
}

#[test]
fn a_request_carrying_nothing_is_not() {
    assert!(!Token::mint(&given()).is_some_and(|token| token.carried_by(None)));
}

#[test]
fn a_host_naming_this_address_is_here() {
    assert!(host_is_here(Some("127.0.0.1:8471"), &bound()));
    assert!(host_is_here(Some("localhost:8471"), &bound()));
    assert!(host_is_here(Some("[::1]:8471"), &bound()));
    assert!(host_is_here(Some("stack.localhost:8471"), &bound()));
}

#[test]
fn a_host_naming_another_port_is_not() {
    assert!(!host_is_here(Some("localhost:9000"), &bound()));
}

#[test]
fn a_host_naming_somewhere_else_is_not() {
    assert!(!host_is_here(Some("example.com:8471"), &bound()));
}

#[test]
fn a_host_carrying_no_port_is_not() {
    assert!(!host_is_here(Some("localhost"), &bound()));
}

#[test]
fn a_host_carrying_something_that_is_not_a_port_is_not() {
    assert!(!host_is_here(Some("localhost:doorway"), &bound()));
}

#[test]
fn a_request_without_a_host_is_refused() {
    assert!(!host_is_here(None, &bound()));
}

#[test]
fn an_origin_naming_this_address_is_here() {
    assert!(origin_is_here(Some("http://localhost:8471"), &bound()));
    assert!(origin_is_here(Some("127.0.0.1:8471"), &bound()));
}

#[test]
fn an_origin_naming_somewhere_else_is_not() {
    assert!(!origin_is_here(Some("http://evil.example:8471"), &bound()));
}

#[test]
fn a_request_stating_no_origin_is_allowed() {
    assert!(origin_is_here(None, &bound()));
}

/// Offered past this machine, an address is let through and a name is not.
///
/// There is no list of the addresses this machine answers on — they vary by
/// machine, change with the network, and are different again on a laptop that
/// moves — so what is held is the shape of the word. A rebinding attack needs a
/// name, because what it rebinds is a name; an address typed into a browser is
/// not one and cannot be made to resolve anywhere.
#[test]
fn offered_to_a_network_an_address_reaches_it_and_a_name_still_does_not() {
    assert!(host_is_here(Some("192.168.1.10:8471"), &beyond()));
    assert!(host_is_here(Some("[fe80::1]:8471"), &beyond()));
    assert!(host_is_here(Some("localhost:8471"), &beyond()));
    assert!(!host_is_here(Some("lemonfiber.local:8471"), &beyond()));
    assert!(!host_is_here(Some("evil.example:8471"), &beyond()));
    // And the port is still held, whichever address named it.
    assert!(!host_is_here(Some("192.168.1.10:9000"), &beyond()));
    // On this machine, an address off loopback reaches nothing at all.
    assert!(!host_is_here(Some("192.168.1.10:8471"), &bound()));
}

/// Served encrypted on a network, the one name pairing gives a phone is let through,
/// in whatever case it arrives, and every other name is still refused.
#[test]
fn the_name_a_phone_was_given_reaches_it_and_no_other_name_does() {
    let paired = Binding {
        named: Some("den.local".to_owned()),
        ..beyond()
    };
    assert!(host_is_here(Some("den.local:8471"), &paired));
    assert!(host_is_here(Some("Den.Local:8471"), &paired));
    assert!(host_is_here(Some("192.168.1.10:8471"), &paired));
    assert!(!host_is_here(Some("den.local:9000"), &paired));
    assert!(!host_is_here(Some("evil.example:8471"), &paired));
    assert!(!host_is_here(Some("den.local:8471"), &beyond()));
    // A name is only ever let through past this machine, whatever a binding names.
    let here = Binding {
        named: Some("den.local".to_owned()),
        ..bound()
    };
    assert!(!host_is_here(Some("den.local:8471"), &here));
}

/// A page served encrypted names itself `https`, and is held to the same address.
#[test]
fn an_encrypted_page_is_held_to_the_same_address() {
    assert!(origin_is_here(Some("https://localhost:8471"), &bound()));
    assert!(origin_is_here(Some("https://192.168.1.10:8471"), &beyond()));
    assert!(!origin_is_here(
        Some("https://evil.example:8471"),
        &beyond()
    ));
}

#[test]
fn a_credential_presented_says_nothing_it_holds() {
    let said = format!("{:?}", Presented("a-session-token".to_owned()));
    assert_eq!(said, "Presented");
}

#[test]
fn the_console_is_this_servers_name_over_https_or_a_loopback_name_in_the_clear() {
    let named = Binding {
        port: 8471,
        beyond: true,
        named: Some("house.example".to_owned()),
    };
    let read = |origin: &str, at: &Binding| {
        console(Some(origin), at).map(|console| (console.origin, console.host))
    };
    assert_eq!(
        read("https://House.example:8471", &named),
        Some((
            "https://House.example:8471".to_owned(),
            "house.example".to_owned()
        ))
    );
    assert_eq!(
        read("http://localhost:8471", &bound()),
        Some(("http://localhost:8471".to_owned(), "localhost".to_owned()))
    );
    for (origin, at) in [
        ("http://house.example:8471", &named),
        ("https://127.0.0.1:8471", &named),
        ("https://house.example", &named),
        ("https://house.example:9999", &named),
        ("ftp://localhost:8471", &bound()),
    ] {
        assert_eq!(read(origin, at), None, "{origin}");
    }
    assert!(console(None, &bound()).is_none());
}
