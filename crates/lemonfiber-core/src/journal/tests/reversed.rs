//! Changes undone by being left as they are: a key, a device key, the overlay, a
//! certificate, a quality sync and a guard moved in place, each named by the reversal it
//! would have.

use super::super::{Action, Change, Kind};
use crate::instant::Instant;

/// A mint is put back by revoking the key it made, and a revoke names the reversal it
/// would have, which nothing carries out.
#[test]
fn a_key_change_is_reversed_by_name() {
    let change = |kind: Kind| Change {
        at: Instant::from_seconds(1),
        operation: "key".to_owned(),
        target: "ha".to_owned(),
        kind,
    };
    let minted = change(Kind::KeyMinted {
        name: "ha".to_owned(),
        scope: "read".to_owned(),
    });
    let revoked = change(Kind::KeyRevoked {
        name: "ha".to_owned(),
        scope: "read".to_owned(),
    });
    assert_eq!(
        minted.undo().action,
        Action::Revoke {
            name: "ha".to_owned()
        }
    );
    assert_eq!(
        revoked.undo().action,
        Action::Reinstate {
            name: "ha".to_owned()
        }
    );
}

#[test]
fn a_device_key_change_is_reversed_by_name() {
    let change = |kind: Kind| Change {
        at: Instant::from_seconds(1),
        operation: "device-key".to_owned(),
        target: "pixel".to_owned(),
        kind,
    };
    let undone = |kind: Kind| change(kind).undo().action;
    let pixel = || "pixel".to_owned();
    assert_eq!(
        undone(Kind::DeviceKeyRegistered {
            name: pixel(),
            backing: "tee".to_owned(),
        }),
        Action::RevokeDevice { name: pixel() }
    );
    assert_eq!(
        undone(Kind::DeviceKeyRevoked { name: pixel() }),
        Action::ReinstateDevice { name: pixel() }
    );
    assert_eq!(
        undone(Kind::DeviceKeyMetadataImported { serial: 92 }),
        Action::KeepMetadata { serial: 92 }
    );
    assert_eq!(
        undone(Kind::cleaned("/data/film.mkv")),
        Action::LeaveCleaned {
            path: "/data/film.mkv".to_owned()
        }
    );
    assert_eq!(
        undone(Kind::Deleted {
            files: Box::new(crate::app::putting_back::Deleting {
                target: "lidarr".to_owned(),
                unit: crate::collected::Unit::Music(crate::ports::service::MusicUnit::Album),
                title: "Kind of Blue".to_owned(),
                reference: "mbid-kind-of-blue".to_owned(),
                files: Some(12),
                bytes: Some(1),
                uncounted: None,
                became: None,
                at: Vec::new(),
            }),
        }),
        Action::Unask {
            unit: crate::collected::Unit::Music(crate::ports::service::MusicUnit::Album),
            reference: "mbid-kind-of-blue".to_owned(),
            kept: "Kind of Blue".to_owned(),
            whole: false,
        }
    );
    for kind in [
        Kind::PushEndpointRegistered {
            name: "pixel".to_owned(),
        },
        Kind::PushEndpointRemoved {
            name: "pixel".to_owned(),
        },
    ] {
        assert_eq!(
            change(kind).undo().action,
            Action::PushEndpoint {
                name: "pixel".to_owned()
            }
        );
    }
    assert_eq!(
        change(Kind::DeviceApproved {
            member: "Ada".to_owned(),
        })
        .undo()
        .action,
        Action::LetIn {
            member: "Ada".to_owned()
        }
    );
}

#[test]
fn a_change_to_the_overlay_is_reversed_by_leaving_it() {
    let overlaid = Change {
        at: Instant::from_seconds(1),
        operation: "overlay".to_owned(),
        target: "/cfg/overlay.yml".to_owned(),
        kind: Kind::Overlaid {
            path: "/cfg/overlay.yml".to_owned(),
            previous: None,
            current: Some("a".to_owned()),
        },
    };
    assert_eq!(
        overlaid.undo().action,
        Action::Leave {
            path: "/cfg/overlay.yml".to_owned()
        }
    );
}

#[test]
fn a_replaced_certificate_is_reversed_by_leaving_it() {
    let replaced = Change {
        at: Instant::from_seconds(1),
        operation: "internal-certificate".to_owned(),
        target: "jellyfin".to_owned(),
        kind: Kind::Certified {
            service: "jellyfin".to_owned(),
            previous: Some("a".to_owned()),
            current: "b".to_owned(),
        },
    };
    assert_eq!(
        replaced.undo().action,
        Action::Unreplaced {
            service: "jellyfin".to_owned()
        }
    );
}

/// A route out of the machine survives the log format with both routes, and is reversed by
/// leaving it as the apply handed it.
#[test]
fn a_route_out_round_trips_and_is_reversed_by_leaving_it() {
    let routed = Change {
        at: Instant::from_seconds(1),
        operation: crate::seed::OPERATION.to_owned(),
        target: "seerr".to_owned(),
        kind: Kind::RoutedOut {
            service: "seerr".to_owned(),
            previous: crate::ports::service::RouteOut::default(),
            current: crate::ports::service::RouteOut {
                proxy: Some("http://seerr-egress:3128".to_owned()),
                carried: ["api.themoviedb.org".to_owned()].into(),
                direct: ["seerr-adapter".to_owned()].into(),
            },
        },
    };
    let read: Result<Change, _> =
        serde_json::from_str(&serde_json::to_string(&routed).unwrap_or_default());
    assert_eq!(read.ok(), Some(routed.clone()));
    assert_eq!(
        routed.undo().action,
        Action::Unrouted {
            service: "seerr".to_owned()
        }
    );
}

/// A quality sync survives the log format with its diff, and is reversed by leaving the
/// curator as it left it.
#[test]
fn a_quality_sync_round_trips_and_is_reversed_by_leaving_it() {
    let synced = Change {
        at: Instant::from_seconds(1),
        operation: crate::quality::OPERATION.to_owned(),
        target: "Sonarr".to_owned(),
        kind: Kind::QualitySynced {
            curator: "Sonarr".to_owned(),
            diff: crate::model::SyncDiff {
                scores_changed: vec![crate::model::ScoreChange {
                    profile: "WEB-1080p".to_owned(),
                    format: "WEB Tier 01".to_owned(),
                    from: Some(50),
                    to: 1_700,
                }],
                ..crate::model::SyncDiff::default()
            },
            unread: None,
        },
    };
    let read: Result<Change, _> =
        serde_json::from_str(&serde_json::to_string(&synced).unwrap_or_default());
    assert_eq!(read.ok(), Some(synced.clone()));
    assert_eq!(
        synced.undo().action,
        Action::Unsynced {
            curator: "Sonarr".to_owned()
        }
    );
}

/// A first preset handed with no diff survives the log format with why the catalogue was
/// unread, and is reversed as a sync's diff is, by leaving the curator as it left it.
#[test]
fn a_first_preset_handed_round_trips_and_is_reversed_by_leaving_it() {
    let handed = Change {
        at: Instant::from_seconds(1),
        operation: crate::quality::OPERATION.to_owned(),
        target: "Sonarr".to_owned(),
        kind: Kind::QualitySynced {
            curator: "Sonarr".to_owned(),
            diff: crate::model::SyncDiff::default(),
            unread: Some(crate::journal::Unread {
                preset: "balanced".to_owned(),
                why: "no clone".to_owned(),
            }),
        },
    };
    let read: Result<Change, _> =
        serde_json::from_str(&serde_json::to_string(&handed).unwrap_or_default());
    assert_eq!(read.ok(), Some(handed.clone()));
    assert_eq!(
        handed.undo().action,
        Action::Unsynced {
            curator: "Sonarr".to_owned()
        }
    );
}

/// A guard moved onto its plugin survives the log format with the release that moved it,
/// and is reversed by leaving it on its plugin.
#[test]
fn a_guard_moved_in_place_round_trips_and_is_reversed_by_leaving_it() {
    let moved = Change {
        at: Instant::from_seconds(1),
        operation: "plugin request-gate".to_owned(),
        target: "request-gate".to_owned(),
        kind: Kind::MovedInPlace {
            service: "request-gate".to_owned(),
            release: "0.18.0".to_owned(),
        },
    };
    let line = serde_json::to_string(&moved).unwrap_or_default();

    assert_eq!(
        serde_json::from_str::<Change>(&line).ok(),
        Some(moved.clone()),
        "{line}"
    );
    assert!(line.contains(r#""release":"0.18.0""#), "{line}");
    assert_eq!(
        moved.undo().action,
        Action::Unmoved {
            service: "request-gate".to_owned()
        }
    );
}
