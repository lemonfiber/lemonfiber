//! How a minted secret and the stand-in for one are written and read.

use super::*;

#[test]
fn a_minted_secret_is_written_back_as_the_manifest_said_it() {
    for (minted, written) in [
        (Minted::Not, None),
        (Minted::Key, Some("minted = true")),
        (Minted::Password, Some("minted = \"password\"")),
        (Minted::Email, Some("minted = \"email\"")),
        (Minted::Name, Some("minted = \"name\"")),
    ] {
        let declared = Secret {
            serves: None,
            id: "admin-password".to_owned(),
            of: "jellyfin".to_owned(),
            why: "Its administrator's password".to_owned(),
            minted,
            carried_from: None,
            lapses_s: None,
            recorded_with: None,
            was: None,
            needs: crate::container::choices::Needs::new(),
        };
        let text = toml::to_string(&declared).unwrap_or_default();
        assert_eq!(
            text.lines().find(|line| line.starts_with("minted")),
            written
        );
        assert_eq!(toml::from_str::<Secret>(&text).ok(), Some(declared));
    }
}

#[test]
fn a_minted_shape_reads_back_as_it_is_written_false_included() {
    for (minted, written) in [
        (Minted::Not, serde_json::json!(false)),
        (Minted::Key, serde_json::json!(true)),
        (Minted::Password, serde_json::json!("password")),
        (Minted::Email, serde_json::json!("email")),
        (Minted::Name, serde_json::json!("name")),
    ] {
        assert_eq!(serde_json::to_value(minted).ok(), Some(written.clone()));
        assert_eq!(serde_json::from_value::<Minted>(written).ok(), Some(minted));
    }
}

#[test]
fn a_stand_in_reads_minted_as_one_made_for_the_run_and_anything_else_as_a_constant() {
    let read = |text: &str| toml::from_str::<BTreeMap<String, Value>>(text).ok();
    let setting = |recorded_with: Option<RecordedWith>| {
        Value::Setting(Setting {
            setting: "gluetun:endpoint".to_owned(),
            default: Constant::Text(String::new()),
            recorded_with,
            was: None,
            needs: crate::container::choices::Needs::new(),
            one_of: None,
            description: None,
            reached_at: false,
        })
    };
    let declared = read(
        "MADE = { setting = \"gluetun:endpoint\", default = \"\", recorded_with = \"minted\" }\n\
         ADDRESS = { setting = \"gluetun:endpoint\", default = \"\", recorded_with = \"192.0.2.1\" }\n\
         PORT = { setting = \"gluetun:endpoint\", default = \"\", recorded_with = 51820 }\n\
         NONE = { setting = \"gluetun:endpoint\", default = \"\" }",
    );
    assert_eq!(
        declared,
        Some(env(vec![
            ("MADE", setting(Some(RecordedWith::Minted))),
            (
                "ADDRESS",
                setting(Some(RecordedWith::Constant(Constant::Text(
                    "192.0.2.1".to_owned()
                ))))
            ),
            (
                "PORT",
                setting(Some(RecordedWith::Constant(Constant::Number(51820))))
            ),
            ("NONE", setting(None)),
        ]))
    );
    let written = declared
        .as_ref()
        .and_then(|declared| toml::to_string(declared).ok())
        .unwrap_or_default();
    assert_eq!(read(&written), declared, "{written}");
    assert!(written.contains("recorded_with = \"minted\""), "{written}");
    assert!(
        !written.contains("NONE = { default = \"\", recorded_with"),
        "{written}"
    );
}

#[test]
fn a_stand_in_holding_a_control_character_is_refused_and_one_made_for_the_run_is_not() {
    let stood_in = |recorded_with: RecordedWith| {
        Value::Setting(Setting {
            setting: "domain".to_owned(),
            default: Constant::Text(String::new()),
            recorded_with: Some(recorded_with),
            was: None,
            needs: crate::container::choices::Needs::new(),
            one_of: None,
            description: None,
            reached_at: false,
        })
    };
    let named = env(vec![
        (
            "BROKEN",
            stood_in(RecordedWith::Constant(Constant::Text("a\nb".to_owned()))),
        ),
        ("MADE", stood_in(RecordedWith::Minted)),
    ]);
    let said = wrong(&plain(&named));
    assert_eq!(
        said,
        vec!["service jellyfin.env.BROKEN: \"a\\nb\" holds a control character".to_owned()]
    );
}
