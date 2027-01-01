//! A part a choice of filler passed over is written out of its form.

use serde_norway::Value as Yaml;

use super::{carried, entry};
use crate::project::{REPLACED, Reading, generated};
use crate::wiring::Chosen;

fn profiles(entry: &Yaml) -> Vec<String> {
    entry
        .get("profiles")
        .and_then(Yaml::as_sequence)
        .map(|profiles| {
            profiles
                .iter()
                .filter_map(|one| one.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_part_passed_over_is_written_under_a_profile_no_form_starts() {
    let manifest = carried();
    let chosen = Chosen::read(Some("indexer.search=nzbhydra2"));

    let project = generated(&manifest, &[], &chosen, &Reading::bare());

    let replaced = REPLACED.to_owned();
    assert!(profiles(&entry(&project, "prowlarr")).contains(&replaced));
    assert!(!profiles(&entry(&project, "nzbhydra2")).contains(&replaced));
    assert!(!entry(&project, "prowlarr").is_null());
}

/// A part passed over that no fence can be written for stays out of its form as passed
/// over, and is not named among what a start leaves out for want of one.
#[test]
fn a_part_passed_over_is_not_named_as_left_out_for_want_of_a_fence() {
    let manifest = carried();
    let installed = crate::test_support::adapted::installed_parts();
    let guard = lemonfiber_manifest::container::EGRESS_GUARD;
    let of = |chosen: &Chosen| generated(&manifest, &installed, chosen, &Reading::bare());
    let named = |project: &crate::project::Project| {
        project
            .unfenced
            .iter()
            .any(|(service, _)| service == "gluetun-adapter")
    };

    let declined = of(&Chosen::read(None).declining(guard));

    assert!(named(&of(&Chosen::read(None))));
    assert!(!named(&declined));
    assert!(profiles(&entry(&declined, "gluetun-adapter")).contains(&REPLACED.to_owned()));
}

/// Emby takes Jellyfin's place alone: what serves music, audiobooks and books stays in its
/// form, on the volumes it holds with no choice made, so a start brings back one an earlier
/// choice stopped with everything it kept.
#[test]
fn a_media_server_that_serves_nothing_watched_stays_in_its_form_on_its_own_volumes() {
    let manifest = carried();
    let emby = crate::test_support::adapted::Adapted {
        plugin: "emby",
        adapter: "emby-adapter",
        port: 40_000,
    };
    let installed: Vec<_> = crate::test_support::adapted::installed_parts()
        .into_iter()
        .chain(emby.installed())
        .collect();
    let of = |chosen: &Chosen| generated(&manifest, &installed, chosen, &Reading::bare());
    let replaced = REPLACED.to_owned();

    let unchosen = of(&Chosen::read(None));
    let project = of(&Chosen::read(Some(
        "media.serve=emby-adapter,identity.source=emby-adapter",
    )));

    for part in ["jellyfin", "jellyfin-adapter"] {
        assert!(
            profiles(&entry(&project, part)).contains(&replaced),
            "{part}"
        );
    }
    for part in ["navidrome", "audiobookshelf", "calibre-web-automated"] {
        let written = entry(&project, part);
        assert!(!written.is_null(), "{part}");
        assert!(!profiles(&written).contains(&replaced), "{part}");
        assert_eq!(
            written.get("volumes"),
            entry(&unchosen, part).get("volumes"),
            "{part}"
        );
    }
}

/// The networks the service behind an invitation's page is on that lead to a media server, as
/// the services beside it on each.
fn servers_beside_the_page(chosen: &Chosen) -> Vec<String> {
    let emby = crate::test_support::adapted::Adapted {
        plugin: "emby",
        adapter: "emby-adapter",
        port: 40_000,
    };
    let installed: Vec<_> = crate::test_support::adapted::installed_parts()
        .into_iter()
        .chain(emby.installed())
        .collect();
    let project = generated(&carried(), &installed, chosen, &Reading::bare());
    let beside = project.topology.beside("decline");
    let hosted = project.topology.beside("decline-fence");
    ["jellyfin", "emby"]
        .into_iter()
        .filter(|server| beside.contains(*server) || hosted.contains(*server))
        .map(str::to_owned)
        .collect()
}

/// The page an invitation is answered on works only while the service behind it reaches the
/// server that holds the accounts: it moves to Emby's network with the household and back, and
/// is on no network with the one the household left.
#[test]
fn the_invitation_service_moves_to_the_network_of_the_server_the_household_moves_to() {
    let emby = "media.serve=emby-adapter,identity.source=emby-adapter";
    let jellyfin = "media.serve=jellyfin-adapter,identity.source=jellyfin-adapter";

    for (chosen, server) in [
        (jellyfin, "jellyfin"),
        (emby, "emby"),
        (jellyfin, "jellyfin"),
    ] {
        assert_eq!(
            servers_beside_the_page(&Chosen::read(Some(chosen))),
            [server],
            "{chosen}"
        );
    }
    assert_eq!(servers_beside_the_page(&Chosen::read(None)), ["jellyfin"]);
}
