use super::{
    Application, ApplicationKind, Candidate, Category, Credential, Diagnose, DownloadClient,
    EpisodeNumbers, Failure, FoundItem, Identity, Image, Item, Medium, Protocol,
    RegisteredApplication, RootFolder, Signed, SubtitledItem,
};
use lemonfiber_error::{Severity, State};

#[test]
fn an_absent_service_is_skipped_rather_than_failed() {
    let problem = Failure::Unavailable {
        service: "sonarr".to_owned(),
    }
    .problem();
    assert_eq!(problem.severity, Severity::Warning);
    assert!(problem.summary.contains("skipped"));
}

#[test]
fn a_rejected_credential_is_answered_by_the_check_that_names_it_and_what_gives_one_that_works() {
    let problem = Failure::Unauthorised {
        service: "sonarr".to_owned(),
    }
    .problem();
    assert_eq!(problem.state, State::Actionable);
    let advised: Vec<_> = problem
        .remedies
        .iter()
        .filter_map(|remedy| remedy.detail.as_deref())
        .collect();
    assert_eq!(advised, vec!["lemonfiber doctor"]);
}

#[test]
fn a_credential_that_was_not_asked_about_again_says_so() {
    let remembered = Failure::Remembered {
        service: "sonarr".to_owned(),
    };
    let problem = remembered.problem();

    assert!(remembered.is_unauthorised());
    assert_eq!(problem.code.as_str(), "SEED-2");
    assert!(
        problem.summary.contains("earlier") && problem.summary.contains("not asked again"),
        "{}",
        problem.summary
    );
    let remedy = problem.remedies.first();
    assert_eq!(
        remedy.and_then(|remedy| remedy.detail.as_deref()),
        Some("lemonfiber doctor")
    );
}

#[test]
fn an_unrecognised_answer_admits_ignorance_rather_than_guessing() {
    let problem = Failure::Refused {
        service: "sonarr".to_owned(),
        detail: "500 Internal Server Error".to_owned(),
    }
    .problem();
    assert_eq!(problem.state, State::Unknown);
    assert_eq!(problem.detail.as_deref(), Some("500 Internal Server Error"));
    assert!(!problem.remedies.is_empty(), "escalation is still offered");
}

#[test]
fn a_plugin_that_is_behind_is_named_with_the_command_that_updates_it() {
    let problem = Failure::Unsupported {
        service: "a-service".to_owned(),
        detail: "it declares a.contract@1 at minor 0".to_owned(),
        behind: Some("a-plugin".to_owned()),
    }
    .problem();

    assert_eq!(problem.code.as_str(), "SEED-6");
    assert_eq!(
        problem.summary,
        "the installed a-plugin does not do this yet, so nothing was changed"
    );
    let remedy = problem.remedies.first();
    assert_eq!(
        remedy.map(|remedy| remedy.action.as_str()),
        Some("Update a-plugin, then try again")
    );
    assert_eq!(
        remedy.and_then(|remedy| remedy.detail.as_deref()),
        Some("lemonfiber plugin update a-plugin")
    );
    assert!(
        problem
            .detail
            .is_some_and(|detail| detail.contains("a.contract@1 at minor 0"))
    );
}

#[test]
fn an_unsupported_api_version_is_reported_with_a_remedy() {
    let problem = Failure::Unsupported {
        service: "sonarr".to_owned(),
        detail: "there is no /api/v3".to_owned(),
        behind: None,
    }
    .problem();
    assert_eq!(problem.severity, Severity::Error);
    assert_eq!(problem.detail.as_deref(), Some("there is no /api/v3"));
    assert!(
        !problem.remedies.is_empty(),
        "aligning the versions is offered as the way out"
    );
}

#[test]
fn a_refusal_of_what_was_asked_is_its_own_error_and_keeps_the_services_words() {
    let problem = Failure::Disallowed {
        service: "flaresolverr".to_owned(),
        detail: "a page inside the household".to_owned(),
    }
    .problem();
    assert_eq!(problem.code.as_str(), "SEED-5");
    assert_eq!(problem.severity, Severity::Error);
    assert_eq!(
        problem.detail.as_deref(),
        Some("a page inside the household")
    );
}

#[test]
fn every_failure_names_the_service_it_is_about() {
    let failures = [
        Failure::Unavailable {
            service: "sonarr".to_owned(),
        },
        Failure::Unauthorised {
            service: "sonarr".to_owned(),
        },
        Failure::Remembered {
            service: "sonarr".to_owned(),
        },
        Failure::Refused {
            service: "sonarr".to_owned(),
            detail: "boom".to_owned(),
        },
        Failure::Unsupported {
            service: "sonarr".to_owned(),
            detail: "boom".to_owned(),
            behind: None,
        },
        Failure::Disallowed {
            service: "sonarr".to_owned(),
            detail: "boom".to_owned(),
        },
    ];
    for failure in &failures {
        assert!(failure.to_string().contains("sonarr"));
        assert!(!failure.problem().remedies.is_empty());
    }
}

#[test]
fn the_things_a_service_is_told_about_are_plain_data() {
    let identity = Identity {
        name: "Sonarr".to_owned(),
        version: "4.0.15".to_owned(),
    };
    assert_eq!(identity.clone(), identity);

    let client = DownloadClient {
        name: "SABnzbd".to_owned(),
        host: "sabnzbd".to_owned(),
        port: 8080,
        protocol: Protocol("sabnzbd".to_owned()),
        credential: Credential::ApiKey("the-key".to_owned()),
        category: Category {
            field: "tvCategory".to_owned(),
            value: "tv".to_owned(),
        },
        completed: None,
    };
    assert_eq!(client.clone().port, 8080);

    let folder = RootFolder {
        path: "/data/media/tv".to_owned(),
        media_type: "tv".to_owned(),
    };
    assert_eq!(folder.clone().media_type, "tv");

    let application = Application {
        name: "Sonarr".to_owned(),
        kind: ApplicationKind::Tv,
        indexer_url: "http://prowlarr:9696".to_owned(),
        base_url: "http://sonarr:8989".to_owned(),
        api_key: "the-key".to_owned(),
    };
    assert_eq!(application.clone().kind, ApplicationKind::Tv);

    let registered = RegisteredApplication {
        id: "3".to_owned(),
        base_url: "http://sonarr:8989".to_owned(),
    };
    assert_eq!(registered.clone(), registered);
}

#[test]
fn a_secret_never_reaches_a_debug_rendering() {
    let rendered = [
        format!("{:?}", Credential::ApiKey("key-secret".to_owned())),
        format!(
            "{:?}",
            Credential::UserPass {
                username: "admin".to_owned(),
                password: "password-secret".to_owned(),
            }
        ),
        format!(
            "{:?}",
            Signed {
                id: "id-alex".to_owned(),
                token: "token-secret".to_owned(),
            }
        ),
    ];
    assert!(
        rendered.iter().all(|one| !one.contains("secret")),
        "{rendered:?}"
    );
    assert!(rendered[1].contains("admin") && rendered[2].contains("id-alex"));
}

#[test]
fn a_picture_crosses_as_base64_and_is_debugged_by_its_size() {
    let image = Image {
        media_type: "image/png".to_owned(),
        bytes: vec![0, 159, 255],
    };
    let written = serde_json::to_value(&image).ok();
    assert_eq!(
        written,
        Some(serde_json::json!({ "media_type": "image/png", "bytes": "AJ//" }))
    );
    let read: Option<Image> = written.and_then(|value| serde_json::from_value(value).ok());
    assert_eq!(read.as_ref(), Some(&image));
    assert_eq!(
        format!("{image:?}"),
        r#"Image { media_type: "image/png", bytes: 3 }"#
    );
    let unreadable = serde_json::json!({ "media_type": "image/png", "bytes": "not base64!" });
    assert!(serde_json::from_value::<Image>(unreadable).is_err());
}

#[test]
fn an_item_answered_without_its_file_is_not_told_and_written_without_one() {
    let read: Result<FoundItem, _> =
        serde_json::from_str(r#"{"id": 7, "title": "Dune", "year": 2021, "monitored": true}"#);
    let Ok(item) = read else {
        unreachable!("an answer without has_file is read: {read:?}");
    };
    let told: Result<FoundItem, _> = serde_json::from_str(
        r#"{"id": 7, "title": "Dune", "year": 2021, "monitored": true, "has_file": false}"#,
    );

    assert_eq!(item.has_file, None);
    assert!(told.is_ok_and(|told| told.has_file == Some(false)));
    assert!(serde_json::to_value(&item).is_ok_and(|written| written.get("has_file").is_none()));
}

#[test]
fn an_item_answered_without_its_reference_is_not_told_and_written_without_one() {
    let read: Result<FoundItem, _> =
        serde_json::from_str(r#"{"id": 7, "title": "Dune", "year": 2021, "monitored": true}"#);
    let Ok(item) = read else {
        unreachable!("an answer without a reference is read: {read:?}");
    };
    let told: Result<FoundItem, _> = serde_json::from_str(
        r#"{"id": 7, "title": "Dune", "year": 2021, "monitored": true, "reference": 438631}"#,
    );

    assert_eq!(item.reference, None);
    assert!(told.is_ok_and(|told| told.reference == Some(438_631)));
    assert!(serde_json::to_value(&item).is_ok_and(|written| written.get("reference").is_none()));
}

#[test]
fn a_shelf_item_answered_without_its_reference_or_place_is_not_told_of_either() {
    let bare = r#"{"id": "e1", "title": "Pilot", "year": null, "medium": "episode",
        "holds": {"poster": false, "backdrop": false, "plays": false}}"#;
    let told = r#"{"id": "e1", "title": "Pilot", "year": null, "medium": "episode",
        "holds": {"poster": false, "backdrop": false, "plays": false},
        "reference": 81189, "episode": {"season": 1, "number": 2}}"#;
    let read: Result<Item, _> = serde_json::from_str(bare);
    let Ok(item) = read else {
        unreachable!("an answer without a reference is read: {read:?}");
    };

    assert_eq!(
        (item.medium, item.reference, item.episode),
        (Medium::Episode, None, None)
    );
    assert!(
        serde_json::from_str::<Item>(told).is_ok_and(|told| told.reference == Some(81_189)
            && told.episode
                == Some(EpisodeNumbers {
                    season: 1,
                    number: 2
                }))
    );
    assert!(serde_json::to_value(&item).is_ok_and(|written| {
        written.get("reference").is_none() && written.get("episode").is_none()
    }));
}

#[test]
fn a_subtitled_item_naming_no_episode_is_the_whole_title_and_written_without_one() {
    let read: Result<SubtitledItem, _> = serde_json::from_str(r#"{"which": "tv", "id": 7}"#);
    let Ok(item) = read else {
        unreachable!("an item naming no episode is read: {read:?}");
    };
    let told: Result<SubtitledItem, _> =
        serde_json::from_str(r#"{"which": "tv", "id": 7, "episode": {"season": 1, "number": 2}}"#);

    assert_eq!(item.episode, None);
    assert!(told.is_ok_and(|told| told.episode
        == Some(EpisodeNumbers {
            season: 1,
            number: 2,
        })));
    assert!(serde_json::to_value(item).is_ok_and(|written| written.get("episode").is_none()));
}

#[test]
fn an_item_naming_a_field_it_does_not_know_is_refused() {
    let read: Result<SubtitledItem, _> =
        serde_json::from_str(r#"{"which": "tv", "id": 7, "part": 2}"#);

    assert!(read.is_err());
}

#[test]
fn a_candidate_answered_without_approximate_is_held_as_itself_and_written_without_it() {
    let bare = r#"{"reference": "OL1A", "name": "Ursula K. Le Guin", "by": null, "year": null,
        "cover": null, "format": null, "state": "may-ask"}"#;
    let read: Result<Candidate, _> = serde_json::from_str(bare);
    let Ok(candidate) = read else {
        unreachable!("a candidate without approximate is read: {read:?}");
    };
    let told: Result<Candidate, _> =
        serde_json::from_str(&bare.replace(r#""may-ask""#, r#""may-ask", "approximate": true"#));
    let derived = serde_json::Value::Bool(true);

    assert!(!candidate.approximate);
    assert!(
        serde_json::to_value(&candidate).is_ok_and(|written| written.get("approximate").is_none())
    );
    assert!(told.as_ref().is_ok_and(|told| told.approximate));
    assert!(
        told.and_then(serde_json::to_value)
            .is_ok_and(|written| written.get("approximate") == Some(&derived))
    );
}

fn radarr() -> super::Endpoint {
    super::Endpoint {
        host: "radarr".to_owned(),
        port: 7878,
        base: String::new(),
    }
}

fn a_key() -> String {
    "key-secret".to_owned()
}

fn withheld(rendered: &[String]) {
    assert!(rendered.iter().all(|one| !one.contains("secret")));
    assert!(rendered.iter().all(|one| one.contains("..")));
}

#[test]
fn a_link_to_a_service_is_debugged_without_its_key() {
    use super::{MediaServerLink, Profiled, Watched};
    use crate::media::Kind;
    use crate::media::preset::Preset;

    withheld(&[
        format!(
            "{:?}",
            Application {
                name: "Sonarr".to_owned(),
                kind: ApplicationKind::Tv,
                indexer_url: "http://prowlarr:9696".to_owned(),
                base_url: "http://sonarr:8989".to_owned(),
                api_key: a_key(),
            }
        ),
        format!(
            "{:?}",
            Watched {
                which: Kind::Movies,
                host: "radarr".to_owned(),
                port: 7878,
                api_key: a_key(),
            }
        ),
        format!(
            "{:?}",
            MediaServerLink {
                at: radarr(),
                key: a_key()
            }
        ),
        format!(
            "{:?}",
            Profiled {
                which: Kind::Movies,
                host: "radarr".to_owned(),
                port: 7878,
                api_key: a_key(),
                preset: Preset::Balanced,
            }
        ),
    ]);
}

#[test]
fn a_target_an_aggregator_or_a_cookie_is_debugged_without_its_secret() {
    use super::{
        Aggregator, AggregatorAt, Cookie, FulfilmentTarget, QualityProfile, RegisteredTarget,
    };
    use crate::media::Kind;

    withheld(&[
        format!(
            "{:?}",
            FulfilmentTarget {
                name: "Radarr".to_owned(),
                at: radarr(),
                moved_from: None,
                key: a_key(),
                kind: Kind::Movies,
                profile: QualityProfile {
                    id: 1,
                    name: "Any".to_owned(),
                },
                folder: "/media/movies".to_owned(),
            }
        ),
        format!(
            "{:?}",
            RegisteredTarget {
                id: "3".to_owned(),
                at: radarr(),
                key: a_key(),
                kind: Kind::Movies,
            }
        ),
        format!(
            "{:?}",
            Aggregator {
                name: "Prowlarr".to_owned(),
                url: "http://prowlarr:9696".to_owned(),
                key: a_key(),
            }
        ),
        format!(
            "{:?}",
            AggregatorAt {
                name: "Prowlarr".to_owned(),
                url: "http://prowlarr:9696".to_owned(),
                protocol: Protocol("torznab".to_owned()),
                key: a_key(),
            }
        ),
        format!(
            "{:?}",
            Cookie {
                name: "cf_clearance".to_owned(),
                value: "cookie-secret".to_owned(),
                domain: "tracker.example".to_owned(),
            }
        ),
    ]);
}
