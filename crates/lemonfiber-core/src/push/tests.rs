use super::{Listed, Record, fingerprint_of, host_of, is_a_browsers, named_host};

/// What a listing shows of a record holds no key.
#[test]
fn a_listing_holds_no_key() {
    let record = Record {
        name: "pixel".to_owned(),
        endpoint: "https://push.example/abc".to_owned(),
        p256dh: "the-public-key".to_owned(),
        auth: "the-secret".to_owned(),
        registered: crate::instant::Instant::from_seconds(1_794_009_600),
        owing: Vec::new(),
        owner: None,
        wakes: Vec::new(),
        last: None,
        failures: Vec::new(),
        proven: None,
        said: Vec::new(),
    };
    let shown = serde_json::to_string(&Listed::from(&record)).unwrap_or_default();
    assert!(shown.contains("pixel"), "{shown}");
    assert!(!shown.contains("the-secret"), "{shown}");
    assert!(!shown.contains("the-public-key"), "{shown}");
}

/// What a listing shows of an address is its host and a fingerprint, never the address.
#[test]
fn a_listing_names_the_address_by_its_host_and_a_fingerprint() {
    let record = Record {
        name: "pixel".to_owned(),
        endpoint: "https://push.example/abc".to_owned(),
        p256dh: "the-public-key".to_owned(),
        auth: "the-secret".to_owned(),
        registered: crate::instant::Instant::from_seconds(1_794_009_600),
        owing: Vec::new(),
        owner: None,
        wakes: Vec::new(),
        last: None,
        failures: Vec::new(),
        proven: None,
        said: Vec::new(),
    };
    let listed = Listed::from(&record);
    assert_eq!(listed.host, "push.example");
    assert_eq!(listed.fingerprint, "f7a263f8786e9f95");
    let shown = serde_json::to_string(&listed).unwrap_or_default();
    assert!(!shown.contains("push.example/abc"), "{shown}");
    assert!(!shown.contains("https://"), "{shown}");
}

#[test]
fn the_host_is_the_host_alone() {
    assert_eq!(
        host_of("https://user:secret@up.example.org:8443/wake/abc?token=1"),
        "up.example.org"
    );
}

#[test]
fn a_fingerprint_is_sixteen_digits_of_the_whole_address() {
    let one = fingerprint_of("https://push.example/abc");
    assert_eq!(one.len(), 16);
    assert!(
        one.chars()
            .all(|digit| matches!(digit, '0'..='9' | 'a'..='f'))
    );
    assert_ne!(one, fingerprint_of("https://push.example/abd"));
}

/// A browser's vendor is matched on the whole host as every comparison reads it, so no
/// spelling of a vendor's name passes for another's, and no other name passes for one.
#[test]
fn a_browsers_vendor_is_matched_on_its_whole_normalised_host() {
    for vendor in [
        "https://fcm.googleapis.com/fcm/send/a",
        "https://FCM.GOOGLEAPIS.COM/fcm/send/a",
        "https://fcm.googleapis.com./fcm/send/a",
        "https://web.push.apple.com/a",
    ] {
        assert!(is_a_browsers(vendor), "{vendor}");
    }
    for other in [
        "https://fcm.googleapis.com.evil.example/a",
        "https://evilfcm.googleapis.com/a",
        "https://fcm.googleapis.com@evil.example/a",
        "https://fcm.googl\u{0435}apis.com/a",
        "https://142.250.0.95/a",
        "https://push.example/a",
    ] {
        assert!(!is_a_browsers(other), "{other}");
    }
}

/// An endpoint is registered only at an ASCII name already normalised: a name that
/// another spelling of would compare differently is refused rather than read.
#[test]
fn an_endpoint_is_registered_only_at_a_plain_ascii_name() {
    assert_eq!(
        named_host("https://FCM.GOOGLEAPIS.COM/a").as_deref(),
        Some("fcm.googleapis.com")
    );
    assert_eq!(
        named_host("https://fcm.googleapis.com@evil.example/a").as_deref(),
        Some("evil.example")
    );
    for refused in [
        "https://fcm.googleapis.com./a",
        "https://push..example/a",
        "https://142.250.0.95/a",
        "https://0x7f.1/a",
        "https://[2001:db8::1]/a",
        "https://fcm.googl\u{0435}apis.com/a",
        "https://xn--pus-0ma.example/a",
        "http://push.example/a",
    ] {
        assert_eq!(named_host(refused), None, "{refused}");
    }
}
