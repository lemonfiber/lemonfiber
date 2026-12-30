//! A change goes back once every later one to the same thing is back.

use super::*;

#[test]
fn a_setting_goes_back_once_the_later_change_to_it_was_put_back() {
    let first = settled("komga:mode", None, Some("slow"));
    let second = settled("komga:mode", Some("slow"), Some("fast"));
    let undone = Change {
        operation: crate::app::putting_back::OPERATION.to_owned(),
        ..settled("komga:mode", Some("fast"), Some("slow"))
    };
    let slow = |name: &str| (name == "komga:mode").then(|| "slow".to_owned());
    let none = |_: &str| None;
    let judged = |later: &[Change]| standing(&first, later, &slow, &none).reversal;
    assert_eq!(judged(&[second.clone(), undone.clone()]), Reversal::Whole);
    assert_eq!(judged(std::slice::from_ref(&second)), Reversal::None);
    assert_eq!(judged(&[undone]), Reversal::None);
    let elsewhere = Change {
        operation: crate::app::putting_back::OPERATION.to_owned(),
        kind: Kind::Made {
            path: "/srv/media".to_owned(),
        },
        ..second.clone()
    };
    assert_eq!(judged(&[second.clone(), elsewhere]), Reversal::None);
    let by_hand = settled("komga:mode", Some("fast"), Some("slow"));
    assert_eq!(judged(&[second, by_hand]), Reversal::None);
}

#[test]
fn a_change_to_an_announce_filter_goes_back_whole_until_a_later_one_to_the_same_filter() {
    let filtered = |id: &str, at| Change {
        at: Instant::from_seconds(at),
        operation: "announce filters".to_owned(),
        target: "films".to_owned(),
        kind: Kind::Filtered {
            id: id.to_owned(),
            previous: None,
            current: None,
            revision: None,
        },
    };
    let none = |_: &str| None;
    let change = filtered("a", 1);
    assert_eq!(
        standing(&change, &[filtered("b", 2)], &none, &none).reversal,
        Reversal::Whole
    );
    let refused = standing(&change, &[filtered("a", 2)], &none, &none);
    assert_eq!(refused.reversal, Reversal::None);
    assert!(refused.refusal.is_some_and(|why| why
        .because
        .contains("a later change to the announce filter films")));
}
