use super::{config, is_pin, sha256};

#[test]
fn a_pin_is_the_sha256_of_the_whole_certificate_in_lower_case_hex() {
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn a_pin_is_a_sha_256_in_lower_case_hexadecimal_and_nothing_else() {
    assert!(is_pin(&sha256(b"a certificate")));
    assert!(!is_pin(&sha256(b"a certificate").to_uppercase()));
    assert!(!is_pin(&"a".repeat(63)));
    assert!(!is_pin(&"g".repeat(64)));
    assert!(!is_pin(""));
}

#[test]
fn nothing_is_reached_where_no_certificate_is_pinned() {
    assert!(config(&[]).is_none());
    assert!(config(&[sha256(b"a certificate")]).is_some());
}
