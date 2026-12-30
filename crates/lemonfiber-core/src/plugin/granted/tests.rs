use super::{granting, Grant, Granting};
use crate::instant::Instant;
use crate::plugin::Installed;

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

/// **A grant letting a service reach the core names that service, and is written and read as
/// the core's.** One naming no service, one naming whose it is and one of another credential
/// are each refused, and never read as somebody else's.
#[test]
fn a_grant_of_the_core_names_the_one_service_it_lets_through() {
    let grant = Grant::of_the_core("charts-adapter", "metrics.render");
    let written = serde_json::to_value(&grant).unwrap_or_default();

    assert_eq!(
        written,
        serde_json::json!({
            "credential": "core",
            "owner": "core",
            "for": "metrics.render",
            "asks": "charts-adapter"
        })
    );
    assert_eq!(
        serde_json::from_value::<Grant>(written).ok(),
        Some(grant.clone())
    );
    assert_eq!(grant.reaching(), Some("charts-adapter"));
    assert_eq!(grant.approval("charts"), "core@charts");
    for refused in [
        serde_json::json!({ "credential": "core", "owner": "core", "for": "metrics.render" }),
        serde_json::json!({ "credential": "core", "owner": "core", "of": "charts", "for": "metrics.render", "asks": "charts" }),
        serde_json::json!({ "credential": "USENET_PASS", "owner": "core", "for": "metrics.render", "asks": "charts" }),
    ] {
        assert!(serde_json::from_value::<Grant>(refused).is_err());
    }
    let named_core = Grant {
        owner: super::Owner::Operator,
        ..grant
    };
    assert_eq!(named_core.reaching(), None);
}

/// The bundle refuses the services this build asks the operator to let through: the two lists
/// of what reaches the core are one.
#[test]
fn what_the_bundle_holds_to_reach_the_core_is_what_this_build_does() {
    use lemonfiber_contract::capabilities::metrics::render;
    let ours: Vec<(&str, u32)> = crate::notify::events::TOLD_OVER
        .into_iter()
        .chain([(render::CAPABILITY, render::MAJOR)])
        .collect();
    assert_eq!(lemonfiber_bundle::REACHING_THE_CORE.to_vec(), ours);
}

#[test]
fn only_the_approval_a_plugin_asks_for_lets_it_through() {
    let reaching = crate::test_support::letting::a_renderer().let_through();
    let asking = Installed {
        granted: vec![crate::test_support::letting::letting("charts", None)],
        ..crate::test_support::letting::a_renderer()
    }
    .let_through();

    assert!(reaching.is_empty() && !super::lets_through(&reaching, "core@charts"));
    assert!(super::lets_through(&asking, "core@charts"));
    assert!(!super::lets_through(&asking, "core@other"));
}

/// A record holding a grant that names no service reads, with that grant counting as none and
/// every other as it stands; one whose grant contradicts itself does not read.
#[test]
fn a_recorded_grant_that_names_no_service_counts_as_none() {
    let installed = crate::test_support::an_installed("reader", Vec::new());
    let read = |granted: serde_json::Value| {
        let mut record = serde_json::to_value(&installed).unwrap_or_default();
        if let Some(record) = record.as_object_mut() {
            record.insert("granted".to_owned(), granted.clone());
            record.insert("declined".to_owned(), granted);
        }
        let read = serde_json::from_value::<Installed>(record).ok()?;
        let named = |grants: Vec<Grant>| -> Vec<String> {
            grants.into_iter().map(|one| one.credential).collect()
        };
        Some((named(read.granted), named(read.declined)))
    };
    let unnamed = serde_json::json!([
        { "credential": "SONARR_API_KEY", "for": "library.curate" },
        { "credential": "core", "owner": "core", "for": "metrics.render" },
        { "credential": "RADARR_API_KEY", "of": "radarr", "for": "library.curate" },
        { "credential": "USENET_PASS", "owner": "operator", "for": "download.usenet" },
    ]);

    let kept = ["RADARR_API_KEY", "USENET_PASS"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(read(unnamed), Some((kept.clone(), kept)));
    let contradicting = serde_json::json!([
        { "credential": "USENET_PASS", "owner": "operator", "of": "sabnzbd", "for": "download.usenet" },
    ]);
    assert_eq!(read(contradicting), None);
}
