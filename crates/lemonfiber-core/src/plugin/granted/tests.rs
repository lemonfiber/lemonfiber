use super::{granting, Grant, Granting};
use crate::instant::Instant;

#[test]
fn each_credential_that_would_cross_is_stated_with_how_it_is_approved() {
    let mut installed = crate::test_support::an_installed("komga", Vec::new());
    installed.granted = vec![Grant {
        credential: "SONARR_API_KEY".to_owned(),
        owner: crate::plugin::Owner::Service("sonarr".to_owned()),
        serves: "library.curate".to_owned(),
        asks: None,
        at: Some(Instant::from_seconds(1_792_864_800)),
    }];

    assert_eq!(
        granting(&installed),
        vec![Granting {
            credential: "SONARR_API_KEY".to_owned(),
            owner: crate::plugin::Whose::Service,
            of: Some("sonarr".to_owned()),
            serves: "library.curate".to_owned(),
            asks: None,
            approval: "SONARR_API_KEY@komga".to_owned(),
        }]
    );
}

#[test]
fn a_plugin_granted_nothing_states_nothing() {
    assert!(granting(&crate::test_support::an_installed("komga", Vec::new())).is_empty());
}

/// **A grant is written with its owner, and `of` only where a service owns it.** The
/// operator's own login is written with no `of`; a service's grant keeps `of` as before; a
/// grant recorded with no owner is a service's; and a grant whose owner and `of` disagree
/// is refused.
#[test]
fn a_grant_is_written_with_its_owner_and_of_only_where_a_service_owns_it() {
    let login = Grant {
        credential: "USENET_PASS".to_owned(),
        owner: super::Owner::Operator,
        serves: "download.usenet".to_owned(),
        asks: Some("sabnzbd".to_owned()),
        at: None,
    };
    let written = serde_json::to_value(&login).unwrap_or_default();

    assert_eq!(
        written,
        serde_json::json!({
            "credential": "USENET_PASS",
            "owner": "operator",
            "for": "download.usenet",
            "asks": "sabnzbd"
        })
    );
    assert_eq!(serde_json::from_value::<Grant>(written).ok(), Some(login));

    let recorded: Result<Grant, _> = serde_json::from_value(serde_json::json!({
        "credential": "SONARR_API_KEY",
        "of": "sonarr",
        "for": "library.curate"
    }));
    assert_eq!(
        recorded.ok().map(|grant| grant.owner),
        Some(super::Owner::Service("sonarr".to_owned()))
    );
    assert_eq!(
        serde_json::to_value(Grant {
            credential: "SONARR_API_KEY".to_owned(),
            owner: super::Owner::Service("sonarr".to_owned()),
            serves: "library.curate".to_owned(),
            asks: None,
            at: None,
        })
        .unwrap_or_default(),
        serde_json::json!({
            "credential": "SONARR_API_KEY",
            "owner": "service",
            "of": "sonarr",
            "for": "library.curate"
        })
    );

    for disagreeing in [
        serde_json::json!({ "credential": "USENET_PASS", "owner": "operator", "of": "sabnzbd", "for": "download.usenet" }),
        serde_json::json!({ "credential": "SONARR_API_KEY", "owner": "service", "for": "library.curate" }),
    ] {
        assert!(serde_json::from_value::<Grant>(disagreeing).is_err());
    }
}

/// A plugin's id and the name of a secret come from its manifest, so each is one word.
#[test]
fn a_plugin_and_a_secret_are_each_one_word_of_the_command() {
    let hostile = "it's $(id)";
    assert!(
        super::grant_command(hostile, hostile).ends_with(&crate::shell::words(&[hostile, hostile]))
    );
    assert!(super::rotate_command(hostile).ends_with(&crate::shell::word(hostile)));
}
