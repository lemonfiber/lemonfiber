use super::{Admitted, Gated, HeldBack, Target, LONGEST_VERSION};

#[test]
fn a_route_is_answered_with_its_credential_by_its_sha_256_and_never_its_value() {
    let gated = Gated {
        target: Target::Curator {
            media_type: "tv".to_owned(),
        },
        path: "tv".to_owned(),
        address: "http://curator:80".to_owned(),
        majors: Vec::new(),
        credential: "the-curators-own-key".to_owned(),
        tokens: vec!["ab".repeat(32)],
    };
    let admitted = Admitted::of(&gated);
    assert_eq!(admitted.target, gated.target);
    assert_eq!(admitted.address, gated.address);
    assert_eq!(admitted.path, gated.path);
    assert_eq!(admitted.majors, gated.majors);
    assert_eq!(admitted.tokens, gated.tokens);
    assert_eq!(
        admitted.credential,
        crate::digest::sha256("the-curators-own-key")
    );
    let answered = serde_json::to_string(&admitted).unwrap_or_default();
    assert!(!answered.contains("the-curators-own-key"), "{answered}");
}

#[test]
fn a_route_names_a_curator_by_the_media_type_it_files_and_the_media_server_by_its_pins() {
    let curator = serde_json::to_value(Target::Curator {
        media_type: "music".to_owned(),
    })
    .unwrap_or_default();
    assert_eq!(
        curator
            .pointer("/curator/media_type")
            .and_then(serde_json::Value::as_str),
        Some("music")
    );
    assert_eq!(
        serde_json::to_value(Target::MediaServer {
            pins: vec!["ab".repeat(32)],
        })
        .unwrap_or_default(),
        serde_json::json!({ "media-server": { "pins": ["ab".repeat(32)] } })
    );
}

#[test]
fn a_route_written_for_a_reader_withholds_its_credential() {
    let gated = Gated {
        target: Target::MediaServer { pins: Vec::new() },
        path: "media".to_owned(),
        address: "http://media:80".to_owned(),
        majors: vec![10],
        credential: "the-media-servers-key".to_owned(),
        tokens: Vec::new(),
    };
    let written = format!("{gated:?}");
    assert!(!written.contains("the-media-servers-key"), "{written}");
    assert!(written.contains("http://media:80"), "{written}");
}

#[test]
fn a_version_is_held_without_control_characters_and_cut_where_it_is_long() {
    let since = crate::Instant::from_seconds(1_799_000_000);
    let held = |said: &str| HeldBack::of("jellyfin", said, since);

    let plain = held("12.0.1\u{1b}[2J\n");
    assert_eq!((plain.version.as_str(), plain.cut), ("12.0.1[2J", false));

    let most = "\u{e9}".repeat(LONGEST_VERSION);
    let longest = held(&format!("{most}\n"));
    assert_eq!((&longest.version, longest.cut), (&most, false));

    let longer = held(&format!("{most}1"));
    assert_eq!((&longer.version, longer.cut), (&most, true));
}
