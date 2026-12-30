use super::super::{Compared, Named, Unread, Was};
use super::{certificate, credentials, exposure, secrets};
use crate::instant::Instant;

const NOW: Instant = Instant::from_seconds(1_800_000_000);

/// The names `compared` gives, with what became of each.
fn names(compared: Result<Compared, Unread>) -> Vec<(String, Was)> {
    let compared = compared.unwrap_or_default();
    let named = compared.names.into_iter();
    named.map(|Named { name, was }| (name, was)).collect()
}

/// Each of `named` as [`names`] gives it.
fn some<const N: usize>(named: [(&str, Was); N]) -> Vec<(String, Was)> {
    named.map(|(name, was)| (name.to_owned(), was)).to_vec()
}

#[test]
fn a_password_that_differs_is_named_and_a_plain_setting_is_not() {
    let then = b"PUID=1000\nSONARR_API_KEY=old\nRADARR_API_KEY=same\nOTHER_API_KEY=gone\n";
    let now = b"PUID=1001\nSONARR_API_KEY=new\nRADARR_API_KEY=same\nTHIRD_API_KEY=since\n";

    assert_eq!(
        names(credentials(Some(now), then, NOW)),
        some([
            ("OTHER_API_KEY", Was::Removed),
            ("SONARR_API_KEY", Was::Changed)
        ])
    );
    assert_eq!(names(credentials(None, then, NOW)).len(), 3);
}

#[test]
fn a_secret_held_apart_is_compared_by_its_value() {
    let held = |value: &str| {
        serde_json::json!({ "held": { "charts.key": {
            "value": value, "from": "minted", "at": 1
        } } })
        .to_string()
        .into_bytes()
    };
    assert_eq!(
        names(secrets(Some(&held("new")), &held("old"), NOW)),
        some([("charts.key", Was::Changed)])
    );
    assert!(names(secrets(Some(&held("old")), &held("old"), NOW)).is_empty());
    assert!(matches!(
        secrets(Some(b"{"), &held("old"), NOW),
        Err(Unread::Now(_))
    ));
    assert!(matches!(secrets(None, b"{", NOW), Err(Unread::Then(_))));
}

#[test]
fn only_what_opens_more_than_now_counts_as_exposed() {
    let then = b"LEMONFIBER_EXPOSED=sonarr=I look at it from work\n\
        LEMONFIBER_MEMBER_KEYS=on\nLAN_BIND=192.168.1.5\n";
    assert_eq!(
        names(exposure(Some(b"LAN_BIND=127.0.0.1\n"), then, NOW)),
        some([
            ("LAN_BIND", Was::Removed),
            ("LEMONFIBER_MEMBER_KEYS", Was::Removed),
            ("sonarr", Was::Removed)
        ])
    );
    assert!(names(exposure(Some(then), b"LAN_BIND=127.0.0.1\n", NOW)).is_empty());
    assert!(
        names(exposure(Some(b""), b"LAN_BIND=192.168.1.5\n", NOW)).is_empty(),
        "every address is open now"
    );
    assert_eq!(
        names(exposure(Some(b"LAN_BIND=192.168.1.5\n"), b"", NOW)),
        some([("LAN_BIND", Was::Changed)])
    );
}

#[test]
fn another_certificate_differs_and_one_that_is_no_text_is_not_read() {
    let differs = |now: Option<&[u8]>, then: &[u8]| certificate(now, then, NOW);
    assert_eq!(differs(Some(b"a"), b"a"), Ok(Compared::default()));
    assert!(differs(Some(b"a"), b"b").is_ok_and(|one| one.unnamed == 1));
    assert!(matches!(differs(Some(b"a"), &[0xff]), Err(Unread::Then(_))));
    assert!(matches!(differs(Some(&[0xff]), b"a"), Err(Unread::Now(_))));
}
