use super::super::carrying_out;
use super::scratch;
use crate::journal::{Action, Undo};

/// A key is revoked by the reversal of a named run, never by this one, so one met here
/// is left standing and named rather than reported as put back.
#[test]
fn a_key_is_left_standing_and_named() {
    let env = scratch("key").join(".env");
    let name = || "ha".to_owned();
    let unask = |whole| Action::Unask {
        unit: crate::collected::Unit::Music(crate::ports::service::MusicUnit::Album),
        reference: "mbid-kind-of-blue".to_owned(),
        kept: "music-1".to_owned(),
        whole,
    };
    for (action, named) in [
        (Action::Revoke { name: name() }, "the key ha"),
        (Action::Reinstate { name: name() }, "the key ha"),
        (Action::RevokeDevice { name: name() }, "the device key ha"),
        (
            Action::ReinstateDevice { name: name() },
            "the device key ha",
        ),
        (
            Action::PushEndpoint { name: name() },
            "the push endpoint ha",
        ),
        (
            Action::KeepMetadata { serial: 92 },
            "the authenticator metadata numbered 92",
        ),
        (
            Action::LetIn {
                member: "Ada".to_owned(),
            },
            "the device Ada let in",
        ),
        (
            Action::Leave {
                path: "/cfg/overlay.yml".to_owned(),
            },
            "the overlay /cfg/overlay.yml",
        ),
        (
            Action::Unreplaced {
                service: "jellyfin".to_owned(),
            },
            "the internal certificate of jellyfin",
        ),
        (Action::Unrepinned, "the certificate paired phones pin"),
        (
            Action::Unmoved {
                service: "decline".to_owned(),
            },
            "decline on its plugin",
        ),
        (
            Action::Unsynced {
                curator: "Sonarr".to_owned(),
            },
            "Sonarr's custom formats and scores",
        ),
        (
            Action::Unrouted {
                service: "seerr".to_owned(),
            },
            "the way out of the machine handed to seerr",
        ),
        (
            Action::Regrab {
                kind: crate::ports::media::TitleKind::Tv,
                title: crate::ports::service::CuratorId::from(9),
                release: "9f86d081".to_owned(),
            },
            "a stuck download dropped",
        ),
        (unask(true), "the ask music-1"),
        (
            unask(false),
            "the ask music-1, for the rest of what the house held in part",
        ),
        (
            Action::Run {
                service: "prowlarr".to_owned(),
                running: true,
            },
            "prowlarr",
        ),
    ] {
        let carried = carrying_out(
            &lemonfiber_adapters::Disk,
            &[Undo {
                target: "ha".to_owned(),
                action,
            }],
            &env,
            Vec::new(),
        )
        .ok();
        assert_eq!(
            carried.map(|carried| (carried.done.len(), carried.beyond_reach)),
            Some((0, vec![named.to_owned()]))
        );
    }
}

/// A file library cleanup deleted has no copy to put back, so it is left and named.
#[test]
fn a_file_cleaned_out_is_left_standing_and_named() {
    let env = scratch("cleaned").join(".env");
    let carried = carrying_out(
        &lemonfiber_adapters::Disk,
        &[Undo {
            target: "radarr".to_owned(),
            action: Action::LeaveCleaned {
                path: "/data/film.mkv".to_owned(),
            },
        }],
        &env,
        Vec::new(),
    )
    .ok();
    assert_eq!(
        carried.map(|carried| (carried.done.len(), carried.beyond_reach)),
        Some((
            0,
            vec!["the file /data/film.mkv library cleanup deleted".to_owned()]
        ))
    );
}

/// An announce filter is put back where what the change left is still what is kept, and is
/// left and named where somebody changed it since.
#[test]
fn an_announce_filter_is_put_back_only_while_it_is_as_the_change_left_it() {
    let env = scratch("filtered").join(".env");
    let rule = || Some(Box::new(crate::test_support::an_announce_rule("films")));
    let carried = |value, left| {
        carrying_out(
            &lemonfiber_adapters::Disk,
            &[Undo {
                target: "films".to_owned(),
                action: Action::Refilter {
                    id: "a".to_owned(),
                    value,
                    left,
                },
            }],
            &env,
            Vec::new(),
        )
        .ok()
        .map(|carried| (carried.done.len(), carried.theirs))
    };
    assert_eq!(carried(rule(), None), Some((1, Vec::new())));
    assert_eq!(
        carried(rule(), None),
        Some((0, vec!["the announce filter films".to_owned()]))
    );
    assert_eq!(carried(None, rule()), Some((1, Vec::new())));
}
