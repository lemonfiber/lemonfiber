use super::super::{Offer, Offers, Stage};
use crate::instant::Instant;

/// What `text` reads as.
fn read(text: &str) -> Option<Offers> {
    serde_json::from_str(text).ok()
}

/// The record 0.19.2 left: ana could decline and join, bo neither.
const RECORD: &str = r#"{
    "1": {"offered": 1785574800, "lapses": 1785747600, "decline": "d1", "claim": "c1"},
    "2": {"offered": 1785578400, "lapses": 1785751200}
}"#;

/// Each offer keeps its times and the hash the decline service knows it by, opens to anybody and
/// is not said to be on an account this program made.
#[test]
fn a_record_of_0_19_2_is_read_as_open_offers() {
    let offers = read(RECORD).unwrap_or_default();
    let open = |offered, claim: Option<&str>| Offer {
        stage: Stage::Open,
        claim: claim.map(str::to_owned),
        ..Offer::begun(Instant::from_seconds(offered))
    };

    assert_eq!(offers.len(), 2);
    assert_eq!(offers.get("1"), Some(&open(1_785_574_800, Some("d1"))));
    assert_eq!(offers.get("2"), Some(&open(1_785_578_400, None)));
}

/// Written again it is in the shape of this build, with nothing of it lost.
#[test]
fn it_is_written_in_the_shape_of_this_build() {
    let offers = read(RECORD).unwrap_or_default();

    let written = serde_json::to_string(&offers).unwrap_or_default();

    assert!(
        written.starts_with(r#"{"format":2,"offers":{"1""#),
        "{written}"
    );
    assert_eq!(read(&written), Some(offers));
}

#[test]
fn one_that_held_nobody_holds_nobody() {
    assert_eq!(read("{}"), Some(Offers::default()));
}

/// Anything else that names no shape is refused, and never read as a record that holds nobody.
#[test]
fn what_is_no_record_of_0_19_2_is_refused() {
    for text in [
        r#"{"1":{"offered":1785574800}}"#,
        r#"{"1":{"offered":1785574800,"lapses":1785747600,"sealed":"s"}}"#,
        r#"{"offers":{}}"#,
        "[]",
        "null",
    ] {
        assert!(read(text).is_none(), "{text}");
    }
}
