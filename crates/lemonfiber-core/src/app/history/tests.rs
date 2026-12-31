use super::{did, history};
use crate::instant::Instant;

/// A region reads as what it was: something written into a file that was there.
#[test]
fn a_region_reads_as_whose_it_is_and_which_file_it_went_into() {
    assert_eq!(
        did(&crate::journal::Kind::Region {
            path: "/stack/config/caddy/Caddyfile".to_owned(),
            key: "config/caddy/Caddyfile".to_owned(),
            owner: "plugin komga".to_owned(),
            written: 0,
        }),
        "wrote plugin komga's region into /stack/config/caddy/Caddyfile"
    );
}

/// A file written over reads as what it was: written over, naming the file.
#[test]
fn a_file_written_over_reads_as_which_file_it_was() {
    assert_eq!(
        did(&crate::journal::Kind::Rewritten {
            path: "/stack/compose/plugins/komga.yml".to_owned(),
            previous: String::new(),
            written: 0,
        }),
        "wrote over /stack/compose/plugins/komga.yml"
    );
}

/// A starting file a replacement wrote reads as whose secret went into which file, never
/// as what it holds.
#[test]
fn a_seeded_file_reads_as_whose_secret_went_into_which_file() {
    assert_eq!(
        did(&crate::journal::Kind::Seeded {
            path: "/stack/config/komga/application.yml".to_owned(),
            plugin: "komga".to_owned(),
            secret: "upstream-key".to_owned(),
            written: 0,
        }),
        "wrote the new value of komga's secret upstream-key into \
         /stack/config/komga/application.yml"
    );
}

/// State moved into a mount tree, and a volume copied into one, read as what they were.
#[test]
fn a_move_and_a_copy_read_as_where_each_went() {
    assert_eq!(
        did(&crate::journal::Kind::Moved {
            from: "/stack/config/jellyfin/cache".to_owned(),
            to: "/stack/mounts/jellyfin/cache".to_owned(),
        }),
        "moved /stack/config/jellyfin/cache to /stack/mounts/jellyfin/cache"
    );
    assert_eq!(
        did(&crate::journal::Kind::Copied {
            volume: "lemonfiber_caddy_data".to_owned(),
            to: "/stack/mounts/caddy/data".to_owned(),
        }),
        "copied the volume lemonfiber_caddy_data to /stack/mounts/caddy/data"
    );
    assert_eq!(
        did(&crate::journal::Kind::Renamed {
            from: "JELLYFIN_MODE".to_owned(),
            to: "MEDIA_SERVER_MODE".to_owned(),
        }),
        "moved the setting JELLYFIN_MODE to MEDIA_SERVER_MODE"
    );
}

/// A device key is named with its backing where it was registered, and alone where revoked.
#[test]
fn a_device_key_reads_as_its_name() {
    assert_eq!(
        did(&crate::journal::Kind::DeviceKeyRegistered {
            name: "pixel".to_owned(),
            backing: "strongbox".to_owned(),
        }),
        "registered the device key pixel, held in strongbox"
    );
    assert_eq!(
        did(&crate::journal::Kind::DeviceKeyRevoked {
            name: "pixel".to_owned(),
        }),
        "revoked the device key pixel"
    );
    assert_eq!(
        did(&crate::journal::Kind::DeviceKeyMetadataImported { serial: 92 }),
        "imported authenticator metadata numbered 92"
    );
}

/// A push endpoint is named by its name, registered or removed.
#[test]
fn a_push_endpoint_reads_as_its_name() {
    assert_eq!(
        did(&crate::journal::Kind::PushEndpointRegistered {
            name: "pixel".to_owned(),
        }),
        "registered the push endpoint pixel"
    );
    assert_eq!(
        did(&crate::journal::Kind::PushEndpointRemoved {
            name: "pixel".to_owned(),
        }),
        "removed the push endpoint pixel"
    );
}

/// A device let in is named by the member alone.
#[test]
fn a_device_let_in_reads_as_the_member_alone() {
    assert_eq!(
        did(&crate::journal::Kind::DeviceApproved {
            member: "Ada".to_owned(),
        }),
        "let Ada's device in by its code"
    );
}

/// A change to the operator's overlay reads as seen, changed or taken away.
#[test]
fn the_overlay_reads_as_changed_or_taken_away() {
    let overlaid = |current: Option<&str>| crate::journal::Kind::Overlaid {
        path: "/cfg/overlay.yml".to_owned(),
        previous: Some("a".to_owned()),
        current: current.map(str::to_owned),
    };
    assert_eq!(
        did(&overlaid(Some("b"))),
        "saw the overlay /cfg/overlay.yml change"
    );
    assert_eq!(
        did(&overlaid(None)),
        "saw the overlay /cfg/overlay.yml taken away"
    );
}

/// A replaced internal certificate reads as replaced, by the service it is of.
#[test]
fn a_replaced_certificate_reads_as_its_service() {
    assert_eq!(
        did(&crate::journal::Kind::Certified {
            service: "jellyfin".to_owned(),
            previous: Some("a".to_owned()),
            current: "b".to_owned(),
        }),
        "replaced the internal certificate of jellyfin"
    );
}

/// A route out of the machine reads as handed, by the service it was handed to.
#[test]
fn a_route_out_reads_as_handed_by_its_service() {
    assert_eq!(
        did(&crate::journal::Kind::RoutedOut {
            service: "seerr".to_owned(),
            previous: crate::ports::service::RouteOut::default(),
            current: crate::ports::service::RouteOut {
                proxy: Some("http://seerr-egress:3128".to_owned()),
                carried: ["api.themoviedb.org".to_owned()].into(),
                direct: ["seerr-adapter".to_owned()].into(),
            },
        }),
        "handed seerr its way out of the machine"
    );
}

/// A replaced certificate paired phones pin reads as replaced.
#[test]
fn a_replaced_pinned_certificate_reads_as_replaced() {
    assert_eq!(
        did(&crate::journal::Kind::Repinned {
            previous: Some("a".to_owned()),
        }),
        "replaced the certificate paired phones pin"
    );
}

/// A quality sync reads as what it recorded, counted.
#[test]
fn a_quality_sync_reads_as_what_it_recorded() {
    let diff = crate::model::SyncDiff {
        formats_created: vec!["WEB Tier 01".to_owned()],
        ..crate::model::SyncDiff::default()
    };
    assert_eq!(
        did(&crate::journal::Kind::QualitySynced {
            curator: "Sonarr".to_owned(),
            diff,
            unread: None,
        }),
        "synced Sonarr's custom formats: 1 created, 0 profiles created, 0 scores changed, 0 \
         removed"
    );
}

/// A first preset handed with no diff reads as the preset handed and why no diff was made.
#[test]
fn a_first_preset_handed_reads_as_handed_with_no_diff() {
    assert_eq!(
        did(&crate::journal::Kind::QualitySynced {
            curator: "Sonarr".to_owned(),
            diff: crate::model::SyncDiff::default(),
            unread: Some(crate::journal::Unread {
                preset: "balanced".to_owned(),
                why: "no clone".to_owned(),
            }),
        }),
        "handed the quality sync the preset balanced for Sonarr, with no diff: the catalogue \
         could not be read: no clone"
    );
}

/// A guard moved onto its plugin reads as moved for good, in the release that moved it.
#[test]
fn a_guard_moved_in_place_reads_as_moved_for_good() {
    assert_eq!(
        did(&crate::journal::Kind::MovedInPlace {
            service: "decline".to_owned(),
            release: "0.18.0".to_owned(),
        }),
        "moved decline onto its plugin as 0.18.0 ships it, for good"
    );
}

/// An update of a plugin reads by the versions it moved between.
#[test]
fn an_update_of_a_plugin_reads_by_its_versions() {
    assert_eq!(
        did(&crate::journal::Kind::Updated {
            previous: "1.2.0".to_owned(),
            current: "1.3.0".to_owned(),
        }),
        "moved from 1.2.0 to 1.3.0"
    );
}

/// A stuck download dropped reads by its kind and title, never its release.
#[test]
fn a_stuck_download_dropped_reads_as_its_title() {
    assert_eq!(
        did(&crate::journal::Kind::Unqueued {
            kind: crate::ports::media::TitleKind::Tv,
            title: crate::ports::service::CuratorId::from(9),
            release: "9f86d081".to_owned(),
        }),
        "dropped a stuck download of tv title 9 and searched for it again"
    );
}

/// A file library cleanup deleted reads by where it was.
#[test]
fn a_file_cleaned_out_reads_as_where_it_was() {
    assert_eq!(
        did(&crate::journal::Kind::cleaned("/data/film.mkv")),
        "cleaned /data/film.mkv out of the library"
    );
}

#[test]
fn an_ask_sent_to_a_curator_reads_as_what_it_asked_for_and_whether_undoing_reaches_it() {
    let asked = |whole| crate::journal::Kind::Asked {
        unit: crate::collected::Unit::Music(crate::ports::service::MusicUnit::Album),
        reference: "mbid-kind-of-blue".to_owned(),
        kept: "music-1".to_owned(),
        whole,
    };
    assert_eq!(
        did(&asked(true)),
        "asked for the album mbid-kind-of-blue, kept as music-1, which undoing removes from its \
         curator, asking it to delete every file held for it"
    );
    assert_eq!(
        did(&asked(false)),
        "asked for the album mbid-kind-of-blue, kept as music-1, the rest of what the house \
         held in part, which undoing leaves as it is"
    );
}

/// A key is named with its scope, minted, collected or revoked.
#[test]
fn a_key_reads_as_its_name_and_scope() {
    assert_eq!(
        did(&crate::journal::Kind::KeyMinted {
            name: "ha".to_owned(),
            scope: "act".to_owned(),
        }),
        "minted the key ha, with the scope act"
    );
    assert_eq!(
        did(&crate::journal::Kind::KeyRevoked {
            name: "ha".to_owned(),
            scope: "act".to_owned(),
        }),
        "revoked the key ha, with the scope act"
    );
    assert_eq!(
        did(&crate::journal::Kind::KeyCollected {
            name: "ha".to_owned(),
            scope: "act".to_owned(),
        }),
        "handed over the key ha, with the scope act, to what collected it"
    );
}

/// A setting the operator has edited since is read off the settings file as it stands,
/// and the change that wrote it is said as no longer one a reversal can put back.
///
/// Driven beside the crate as well as from outside it, because the app layer is
/// compiled twice and a read exercised in only one copy has its coverage counted from
/// the other.
#[test]
fn a_setting_edited_since_is_read_off_the_settings_file() {
    let root_scratch = lemonfiber_fixtures::scratch::Scratch::named("history-edited");
    let root = root_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&root);
    let env = root.join("config").join(".env");
    let settings = crate::config::Settings {
        env_file: Some(env.clone()),
        stack_dir: Some(root.join("data").join("stack")),
        ..crate::config::Settings::default()
    };
    let ctx = crate::test_support::a_context()
        .holding(root_scratch)
        .settings(settings)
        .build();
    let journal = crate::app::targets::layout(&ctx).map(|paths| paths.journal());
    let change = crate::journal::Change {
        at: Instant::from_seconds(2000),
        operation: "config".to_owned(),
        target: ".env".to_owned(),
        kind: crate::journal::Kind::Set {
            key: "DATA_ROOT".to_owned(),
            previous: Some("/srv/before".to_owned()),
            current: "/srv/written".to_owned(),
        },
    };
    if let Some(journal) = &journal {
        if let Some(dir) = journal.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(journal, serde_json::to_string(&change).unwrap_or_default());
    }
    if let Some(dir) = env.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&env, "DATA_ROOT=/srv/edited\n");

    let report = history(&ctx).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&root);

    assert!(
        journal.is_some(),
        "the context resolved nowhere to keep a journal"
    );
    assert_eq!(report.changes.len(), 1, "{report:?}");
    assert!(
        report
            .changes
            .first()
            .and_then(|one| one.because.as_deref())
            .is_some_and(|because| because.contains("/srv/edited")),
        "{report:?}"
    );
}

#[test]
fn a_setting_reads_with_its_values_and_a_secret_by_its_name_alone() {
    use crate::journal::Kind;
    let setting = |current: Option<&str>| Kind::Setting {
        name: "komga:mode".to_owned(),
        previous: None,
        current: current.map(str::to_owned),
        filed: None,
        default: None,
    };
    let secret = |previous: Option<&str>, current: Option<&str>| Kind::Secret {
        name: "komga:token".to_owned(),
        from: "recipe".to_owned(),
        previous: previous.map(str::to_owned),
        current: current.map(str::to_owned),
        filed: None,
    };
    assert_eq!(did(&setting(Some("fast"))), "set komga:mode to fast");
    assert_eq!(did(&setting(None)), "cleared komga:mode");
    assert_eq!(
        did(&secret(None, Some("~1"))),
        "kept the secret komga:token"
    );
    assert_eq!(
        did(&secret(Some("~1"), Some("~2"))),
        "replaced the secret komga:token"
    );
    assert_eq!(
        did(&secret(Some("~1"), None)),
        "forgot the secret komga:token"
    );
}

#[test]
fn a_grant_reads_as_given_or_ended_by_its_credential_and_plugin() {
    let granted = |given: bool| crate::journal::Kind::Granted {
        plugin: "reader".to_owned(),
        grant: crate::test_support::a_grant(),
        given,
    };
    assert_eq!(
        did(&granted(true)),
        "granted LIBRARY_CURATE_TV_API_KEY to reader"
    );
    assert_eq!(
        did(&granted(false)),
        "ended reader's grant of LIBRARY_CURATE_TV_API_KEY"
    );
}

#[test]
fn a_setting_recorded_since_is_read_off_the_settings_store() {
    let root_scratch = lemonfiber_fixtures::scratch::Scratch::named("history-setting");
    let root = root_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let env = config.join(".env");
    let ctx = crate::test_support::a_context()
        .holding(root_scratch)
        .settings(crate::config::Settings {
            env_file: Some(env),
            stack_dir: Some(root.join("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .build();
    let change = crate::journal::Change {
        at: Instant::from_seconds(2000),
        operation: crate::settings::OPERATION.to_owned(),
        target: "komga:mode".to_owned(),
        kind: crate::journal::Kind::Setting {
            name: "komga:mode".to_owned(),
            previous: None,
            current: Some("fast".to_owned()),
            filed: None,
            default: None,
        },
    };
    let _ = std::fs::create_dir_all(&config);
    let _ = std::fs::write(
        config.join(crate::config::paths::JOURNAL),
        serde_json::to_string(&change).unwrap_or_default(),
    );
    let _ = std::fs::write(
        config.join("settings.json"),
        r#"{"schema":1,"written_by":"","values":{"komga:mode":"slow"}}"#,
    );

    let report = history(&ctx).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&root);

    assert!(
        report
            .changes
            .first()
            .and_then(|one| one.because.as_deref())
            .is_some_and(|because| because.contains("komga:mode now holds slow")),
        "{report:?}"
    );
}

#[test]
fn every_kind_of_change_reads_as_what_it_did() {
    use crate::journal::Kind;
    let set = |key: &str, previous: Option<&str>| Kind::Set {
        key: key.to_owned(),
        previous: previous.map(str::to_owned),
        current: "now".to_owned(),
    };
    let said: Vec<String> = [
        Kind::Created {
            resource: "downloadclient".to_owned(),
            id: "1".to_owned(),
        },
        set("USENET_PASS", None),
        set("USENET_PASS", Some("before")),
        set("PORT", None),
        set("PORT", Some("before")),
        Kind::Made {
            path: "/srv".to_owned(),
        },
        Kind::Pinned {
            previous: "1".to_owned(),
            current: "2".to_owned(),
            backup: None,
        },
        Kind::Configured {
            resource: "downloadclient".to_owned(),
            id: "1".to_owned(),
            field: "category".to_owned(),
            previous: None,
            current: "tv".to_owned(),
        },
    ]
    .iter()
    .map(did)
    .collect();
    assert_eq!(
        said,
        [
            "added a downloadclient",
            "set USENET_PASS",
            "changed USENET_PASS, and it had a value before",
            "set PORT to now",
            "changed PORT from before to now",
            "made /srv",
            "moved from 1 to 2",
            "set category on the service",
        ]
    );
}

#[test]
fn a_part_started_or_stopped_reads_as_its_service() {
    let ran = |running: bool| crate::journal::Kind::Ran {
        service: "prowlarr".to_owned(),
        running,
    };
    assert_eq!(did(&ran(true)), "started prowlarr");
    assert_eq!(did(&ran(false)), "stopped prowlarr");
}

#[test]
fn a_restart_reads_as_its_service() {
    assert_eq!(
        did(&crate::journal::Kind::Restarted {
            service: "recyclarr".to_owned(),
        }),
        "restarted recyclarr"
    );
}

#[test]
fn a_cleared_setting_reads_with_the_default_kept_at_the_act() {
    use crate::journal::Kind;
    use crate::model::{ReaderDefault, SettingDefault};
    let cleared = |default: SettingDefault| Kind::Setting {
        name: "komga:mode".to_owned(),
        previous: Some("fast".to_owned()),
        current: None,
        filed: None,
        default: Some(default),
    };
    assert_eq!(
        did(&cleared(SettingDefault::Declared {
            value: "slow".to_owned()
        })),
        "cleared komga:mode, so its default, slow, was written again"
    );
    assert_eq!(
        did(&cleared(SettingDefault::Declared {
            value: String::new()
        })),
        "cleared komga:mode, so its default, empty, was written again"
    );
    assert_eq!(
        did(&cleared(SettingDefault::Nothing)),
        "cleared komga:mode, and nothing declared a default, so nothing was written"
    );
    assert_eq!(
        did(&cleared(SettingDefault::PerReader {
            readers: vec![ReaderDefault {
                service: "komga".to_owned(),
                variable: "MODE".to_owned(),
                default: None,
                met: true,
            }],
        })),
        "cleared komga:mode, so its readers' defaults were written again"
    );
}

/// A service let reach the core, or stopped, reads as which it is and never as a credential.
#[test]
fn letting_a_service_reach_the_core_and_stopping_it_each_read_as_what_they_did() {
    let read = |given: bool| {
        did(&crate::journal::Kind::Granted {
            plugin: "charts".to_owned(),
            grant: crate::plugin::Grant::of_the_core("charts-adapter", "metrics.render"),
            given,
        })
    };
    assert_eq!(
        read(true),
        "let charts-adapter of charts reach lemonfiber from behind its fence"
    );
    assert_eq!(
        read(false),
        "stopped charts-adapter of charts reaching lemonfiber"
    );
}
