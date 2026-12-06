use super::{PlayReport, SubtitleLanguagesReport, TunedReport, WITHHELD};
use crate::ports::service::SubtitleLanguages;

/// Where a live stream or a title plays from carries its pass, so neither report shows it
/// where it is debugged, and each says one is there.
#[test]
fn no_report_shows_a_pass_where_it_is_debugged() {
    let pass = "pass-sealing-a-session";
    let at = || {
        Some(format!(
            "https://house.local:8920/live/ls1/stream.ts?pass={pass}"
        ))
    };
    let tuned = format!(
        "{:?}",
        TunedReport {
            channel: "kids".to_owned(),
            direct: at(),
            transcoded: at(),
            ..TunedReport::default()
        }
    );
    let played = format!(
        "{:?}",
        PlayReport {
            id: "0123456789abcdef0123456789abcdef".to_owned(),
            stream_from: at(),
            ..PlayReport::default()
        }
    );
    for debugged in [tuned, played] {
        assert!(!debugged.contains(pass), "{debugged}");
        assert!(debugged.contains(WITHHELD), "{debugged}");
    }
}

#[test]
fn the_household_languages_are_named_in_their_order_and_never_by_code() {
    let named = |codes: &[&str]| {
        SubtitleLanguagesReport::of(&SubtitleLanguages {
            codes: codes.iter().map(|code| (*code).to_owned()).collect(),
        })
        .languages
    };

    assert_eq!(named(&["nl", "en"]), ["Dutch", "English"]);
    assert_eq!(named(&["en", "nl"]), ["English", "Dutch"]);
    assert_eq!(named(&["nl", "xx"]), ["Dutch"]);
    assert!(named(&[]).is_empty());
    assert_eq!(
        serde_json::to_value(SubtitleLanguagesReport::of(&SubtitleLanguages {
            codes: vec!["fr".to_owned()],
        }))
        .ok(),
        Some(serde_json::json!({ "languages": ["French"] }))
    );
}
