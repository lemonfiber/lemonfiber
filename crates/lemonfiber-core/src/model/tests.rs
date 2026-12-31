use super::{kind, Envelope, VersionReport, API_VERSION};

/// These are plain data, so serialising cannot fail; an empty string on the
/// impossible branch keeps the helper free of a line no test can cover.
fn json<T: serde::Serialize>(envelope: &Envelope<T>) -> String {
    envelope.to_json().unwrap_or_default()
}

#[test]
fn every_payload_carries_the_contract_version() {
    let envelope = Envelope::new(kind::VERSION, 7_u32);
    assert_eq!(envelope.api_version, API_VERSION);
    assert_eq!(
        json(&envelope),
        r#"{"api_version":1,"kind":"version","data":7}"#
    );
}

#[test]
fn a_version_report_serialises_field_for_field() {
    let report = VersionReport {
        binary: "0.1.0".to_owned(),
        supported_schema: vec![1],
        stack: "0.1.0".to_owned(),
        compose: Some("Docker Compose version v2.32.1".to_owned()),
        attestation_status: None,
        changelog: crate::changelog::Notes::unread(),
    };
    assert_eq!(
        json(&Envelope::new(kind::VERSION, report)),
        concat!(
            r#"{"api_version":1,"kind":"version","data":{"binary":"0.1.0","#,
            r#""supported_schema":[1],"stack":"0.1.0","#,
            r#""compose":"Docker Compose version v2.32.1","#,
            r#""attestation_status":null,"#,
            r#""changelog":{"state":"stale","running":null,"releases":[],"#,
            r#""requirements":{}}}}"#
        )
    );
}

/// A run against this machine names no host, and one against another names it.
///
/// Asserted on the wrapper directly rather than through what the run settled,
/// because that is a value latched for the whole process: a test that set it
/// would be deciding for every test beside it, and the wrapper is the thing
/// under test either way.
#[test]
fn a_payload_about_another_machine_says_which_one() {
    assert_eq!(
        Envelope::new(kind::VERSION, 7_u32).host,
        None,
        "a run against this machine carries no host to mistake"
    );
    assert_eq!(
        super::settle_host(None),
        None,
        "and settling nothing leaves it that way"
    );

    let named = Envelope {
        host: Some("ssh://media@nas.local".to_owned()),
        ..Envelope::new(kind::VERSION, 7_u32)
    };
    assert_eq!(
        json(&named),
        r#"{"api_version":1,"kind":"version","data":7,"host":"ssh://media@nas.local"}"#
    );
}

#[test]
fn a_line_names_the_work_that_said_it_and_nothing_else_names_any() {
    assert_eq!(
        json(&Envelope::new(kind::PULL, "Pulling sonarr")),
        r#"{"api_version":1,"kind":"pull","data":"Pulling sonarr"}"#,
        "a line no job said carries no job, so every existing document keeps its shape"
    );
    assert_eq!(
        json(&Envelope::new(kind::PULL, "Pulling sonarr").said_by(Some("9f2c1a7e04b3d815"))),
        r#"{"api_version":1,"kind":"pull","data":"Pulling sonarr","job":"9f2c1a7e04b3d815"}"#,
        "the name sits on the envelope, beside what the kind carries"
    );
    assert_eq!(
        Envelope::new(kind::PULL, "Pulling sonarr")
            .said_by(Some("9f2c1a7e04b3d815"))
            .said_by(None)
            .job,
        None,
        "said by none is said by none, whatever was named before"
    );
}

#[test]
fn an_unreachable_engine_is_absent_rather_than_guessed_at() {
    let report = VersionReport {
        binary: "0.1.0".to_owned(),
        supported_schema: vec![1],
        stack: "0.1.0".to_owned(),
        compose: None,
        attestation_status: None,
        changelog: crate::changelog::Notes::unread(),
    };
    assert!(json(&Envelope::new(kind::VERSION, report)).contains(r#""compose":null"#));
}

#[test]
fn a_back_end_kind_is_named_as_the_contract_spells_it() {
    use super::BackendKind;
    for kind in [
        BackendKind::Ntfy,
        BackendKind::Gotify,
        BackendKind::Webhook,
        BackendKind::Apprise,
        BackendKind::Unifiedpush,
    ] {
        assert_eq!(
            serde_json::to_value(kind).ok(),
            Some(serde_json::Value::from(kind.word()))
        );
    }
}

#[test]
fn an_invitation_is_debugged_without_the_links_that_carry_its_tokens() {
    use super::{Invitation, InvitationStanding, Linked};
    let invitation = Invitation {
        name: "ana".to_owned(),
        address: "https://media.home.arpa".to_owned(),
        join: Some("lemonfiber://join?claim=a-claim-token".to_owned()),
        unjoinable: None,
        caution: None,
        hours: 72,
        withdrawn: Vec::new(),
        suspended: Vec::new(),
        not_taken_back: Vec::new(),
        rehearsed: false,
        standing: InvitationStanding::Made,
        applied: None,
        linked: Linked::Made,
        entry: crate::model::InvitationEntry {
            link: Some("https://decline.home.arpa/invitation/a-link-token".to_owned()),
            code: Some("a-code-token".to_owned()),
            ..crate::model::InvitationEntry::default()
        },
    };
    let debugged = format!("{invitation:?}");

    assert!(debugged.contains("ana"));
    assert!(!debugged.contains("a-link-token"));
    assert!(!debugged.contains("a-code-token"));
    assert!(!debugged.contains("a-claim-token"));
}
