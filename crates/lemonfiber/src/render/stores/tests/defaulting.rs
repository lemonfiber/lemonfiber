//! What a setting that is cleared, or set to its default, says it falls back to.

use lemonfiber_core::model::{ReaderDefault, SettingChange, SettingDefault};

use super::{change, reader};

fn moving(value: Option<&str>, was: Option<&str>, default: SettingDefault) -> SettingChange {
    let mut one = change(value, true);
    if let Some(first) = one.settings.first_mut() {
        first.was = was.map(str::to_owned);
        first.default = default;
    }
    one
}

fn first_lines(change: &SettingChange) -> String {
    super::super::changed(change, false)
        .text()
        .lines()
        .take(4)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_value_equal_to_its_default_is_said_to_be_the_same_as_it() {
    let said = first_lines(&moving(
        Some("Sweden"),
        None,
        SettingDefault::Declared {
            value: "Sweden".to_owned(),
        },
    ));

    assert!(
        said.starts_with("gluetun:countries now holds Sweden, the same as its default.\n"),
        "{said}"
    );
    assert!(
        said.contains("  was          at its default, Sweden"),
        "{said}"
    );
}

#[test]
fn a_setting_that_held_no_value_says_what_it_fell_back_to() {
    let per_reader = SettingDefault::PerReader {
        readers: vec![ReaderDefault {
            service: "sonarr".to_owned(),
            variable: "TZ".to_owned(),
            default: Some("UTC".to_owned()),
            met: true,
        }],
    };
    for (default, was) in [
        (
            SettingDefault::Nothing,
            "at no value, as nothing declares a default",
        ),
        (per_reader, "at each reader's own default"),
    ] {
        let said = first_lines(&moving(Some("Sweden"), None, default));

        assert!(said.contains(&format!("  was          {was}\n")), "{said}");
    }
}

#[test]
fn a_cleared_setting_with_nothing_declared_writes_nothing() {
    let said = first_lines(&moving(None, Some("Sweden"), SettingDefault::Nothing));

    assert!(
        said.starts_with(
            "gluetun:countries was cleared, and nothing declares a default, so nothing is \
             written for it.\n"
        ),
        "{said}"
    );
}

#[test]
fn a_cleared_setting_whose_readers_differ_names_each_met_reader() {
    let reader = |service: &str, default: &str, met: bool| ReaderDefault {
        service: service.to_owned(),
        variable: "TZ".to_owned(),
        default: Some(default.to_owned()),
        met,
    };
    let said = first_lines(&moving(
        None,
        Some("Europe/Amsterdam"),
        SettingDefault::PerReader {
            readers: vec![
                reader("sonarr", "UTC", true),
                reader("radarr", "", true),
                reader("idle", "Asia/Tokyo", false),
            ],
        },
    ));

    assert_eq!(
        said,
        "gluetun:countries was cleared, so each reader's own default is written again:\n\
         \x20 was          Europe/Amsterdam\n\
         \x20 sonarr as TZ, UTC by default\n\
         \x20 radarr as TZ, empty by default"
    );
}
