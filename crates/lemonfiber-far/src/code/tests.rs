use std::net::IpAddr;

use super::{beside, placed, secret, Code};

fn written(stack: &str, certificate: &str, server: &str, secret: &str) -> String {
    format!("{stack},{certificate},{server},{secret}")
}

#[test]
fn a_code_reads_as_it_was_written_and_shows_no_secret() {
    let (pin, once) = ("a".repeat(64), "b".repeat(32));
    let text = written("192.0.2.4:8921", &pin, "localhost:8096", &once);
    let read = Code::read(&format!(" {text}\n"));
    assert_eq!(read.as_ref().map(ToString::to_string), Ok(text));
    let shown = format!("{read:?}");
    assert!(!shown.contains(&once) && !shown.contains(&pin), "{shown}");
}

#[test]
fn a_code_with_a_part_that_does_not_read_is_refused_by_that_part() {
    let (pin, once) = ("a".repeat(64), "b".repeat(32));
    let refused = |text: String| Code::read(&text).err().unwrap_or_default();
    let (stack, server) = ("[2001:db8::1]:8921", "host.docker.internal:8096");
    assert_eq!(refused(written(stack, &pin, server, &once)), "");
    for (text, named) in [
        ("a,b,c".to_owned(), "whole"),
        (
            written("stack", &pin, server, &once),
            "address of the stack",
        ),
        (
            written("a b:1", &pin, server, &once),
            "address of the stack",
        ),
        (written(stack, "a", server, &once), "certificate"),
        (written(stack, &pin, "media:0", &once), "media server"),
        (written(stack, &pin, server, "b"), "secret"),
    ] {
        assert!(refused(text.clone()).contains(named), "{text}");
    }
}

#[test]
fn a_host_is_read_apart_from_its_port() {
    assert_eq!(placed("[::1]:80"), Some(("::1", 80)));
    assert_eq!(placed("media.home:80"), Some(("media.home", 80)));
    for text in ["::1:80", ":80", "media", "media:http", "[media]:80"] {
        assert_eq!(placed(text), None, "{text}");
    }
}

#[test]
fn only_this_machine_is_beside_the_far_end() {
    let elsewhere = IpAddr::from([192, 0, 2, 1]);
    assert!(beside("host.docker.internal", elsewhere));
    assert!(beside("media", IpAddr::from([127, 0, 0, 1])));
    assert!(!beside("media", elsewhere));
}

#[test]
fn a_secret_is_new_each_time() {
    let made = [
        secret(&lemonfiber_random::Os),
        secret(&lemonfiber_random::Os),
    ];
    assert!(made
        .iter()
        .all(|one| one.as_ref().is_some_and(|one| one.len() == 32)));
    assert_ne!(made.first(), made.last());
}
