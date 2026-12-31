use super::{majors, there_still, unusable};
use crate::connecting::address::Unusable;
use crate::error::codes::connect;
use crate::model::ConnectionLeft;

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

/// What is there still is named with why, and both ways on are, each with its command: another
/// try, or ending the connection and taking it out by hand.
#[test]
fn what_is_there_still_names_both_ways_on() {
    let refused = there_still(
        "Living room",
        &[ConnectionLeft {
            what: "gate-a1b2c3".to_owned(),
            why: "it refused the key".to_owned(),
        }],
    );

    assert!(refused.meaning.contains("gate-a1b2c3 (it refused the key)"));
    let typed: Vec<_> = refused
        .remedies
        .iter()
        .map(|one| one.detail.as_deref())
        .collect();
    assert_eq!(
        typed,
        [
            Some("lemonfiber seed"),
            Some("lemonfiber media-server disconnect --forget"),
        ]
    );
    let by_hand = refused.remedies.last().map(|one| one.action.as_str());
    assert!(by_hand.is_some_and(|said| said.contains("API keys") && said.contains("users")));
}
