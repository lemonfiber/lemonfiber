use super::{majors, unusable};
use crate::connecting::address::Unusable;
use crate::error::codes::connect;

#[test]
fn an_address_that_is_none_is_shown_back_and_an_example_given() {
    let refused = unusable(Unusable::NotOne, "192.168.1.20\u{1b}[2J");
    assert_eq!(refused.code, connect::NOT_AN_ADDRESS);
    assert!(refused.summary.contains("192.168.1.20") && !refused.summary.contains('\u{1b}'));

    let alone = unusable(Unusable::ItselfAlone, "http://localhost:8096");
    assert_eq!(alone.code, connect::THIS_COMPUTER_ALONE);
    for refused in [refused, alone] {
        assert_eq!(
            refused
                .remedies
                .first()
                .and_then(|remedy| remedy.detail.as_deref()),
            Some("http://192.168.1.20:8096")
        );
        assert!(refused.meaning.contains("Nothing was changed"));
    }
}

#[test]
fn majors_are_said_as_somebody_would_say_them() {
    assert_eq!(majors(&[10]), "10");
    assert_eq!(majors(&[10, 12]), "10 or 12");
    assert_eq!(majors(&[10, 12, 13]), "10, 12 or 13");
}
