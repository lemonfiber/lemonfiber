//! What choosing one media server over another stops, and what it is refused for, for every
//! pair of the media servers a stack may hold.

use super::{Chosen, service, written};
use crate::plugin::{Installed, Reached};
use crate::wiring::{Refused, replaced, substitute};

const SERVE: &str = lemonfiber_contract::capabilities::media::serve::CAPABILITY;

/// Each media server, the media it serves, and whether the household reaches it by itself.
const SERVERS: [(&str, &[&str], bool); 7] = [
    ("jellyfin", &["movies", "tv"], false),
    ("emby", &["movies", "tv"], false),
    ("plex", &["movies", "tv", "music"], true),
    ("navidrome", &["music"], true),
    ("audiobookshelf", &["audiobooks", "podcasts"], true),
    ("calibre-web", &["books"], true),
    ("komga", &["comics", "books"], true),
];

/// Those the stack holds without anybody asking for them.
const BUNDLED: [&str; 4] = ["jellyfin", "navidrome", "audiobookshelf", "calibre-web"];

/// What each choice over what fills `media.serve` comes to beside the bundled servers.
const BESIDE_THE_BUNDLE: [(&str, &str, &str); 42] = [
    ("jellyfin", "emby", "stops jellyfin"),
    ("jellyfin", "plex", "stops jellyfin"),
    ("jellyfin", "navidrome", "leaves movies tv"),
    ("jellyfin", "audiobookshelf", "leaves movies tv"),
    ("jellyfin", "calibre-web", "leaves movies tv"),
    ("jellyfin", "komga", "leaves movies tv"),
    ("emby", "jellyfin", "stops emby"),
    ("emby", "plex", "stops jellyfin emby"),
    ("emby", "navidrome", "leaves movies tv"),
    ("emby", "audiobookshelf", "leaves movies tv"),
    ("emby", "calibre-web", "leaves movies tv"),
    ("emby", "komga", "leaves movies tv"),
    ("plex", "jellyfin", "stops plex"),
    ("plex", "emby", "stops jellyfin plex"),
    ("plex", "navidrome", "leaves movies tv"),
    ("plex", "audiobookshelf", "leaves movies tv"),
    ("plex", "calibre-web", "leaves movies tv"),
    ("plex", "komga", "leaves movies tv"),
    ("navidrome", "jellyfin", "stops nothing"),
    ("navidrome", "emby", "stops jellyfin"),
    ("navidrome", "plex", "stops jellyfin"),
    ("navidrome", "audiobookshelf", "stops nothing"),
    ("navidrome", "calibre-web", "stops nothing"),
    ("navidrome", "komga", "stops nothing"),
    ("audiobookshelf", "jellyfin", "stops nothing"),
    ("audiobookshelf", "emby", "stops jellyfin"),
    ("audiobookshelf", "plex", "stops jellyfin"),
    ("audiobookshelf", "navidrome", "stops nothing"),
    ("audiobookshelf", "calibre-web", "stops nothing"),
    ("audiobookshelf", "komga", "stops nothing"),
    ("calibre-web", "jellyfin", "stops nothing"),
    ("calibre-web", "emby", "stops jellyfin"),
    ("calibre-web", "plex", "stops jellyfin"),
    ("calibre-web", "navidrome", "stops nothing"),
    ("calibre-web", "audiobookshelf", "stops nothing"),
    ("calibre-web", "komga", "stops nothing"),
    ("komga", "jellyfin", "stops nothing"),
    ("komga", "emby", "stops jellyfin"),
    ("komga", "plex", "stops jellyfin"),
    ("komga", "navidrome", "stops nothing"),
    ("komga", "audiobookshelf", "stops nothing"),
    ("komga", "calibre-web", "stops nothing"),
];

/// What each choice comes to where the two are the only media servers.
const ALONE: [(&str, &str, &str); 42] = [
    ("jellyfin", "emby", "stops jellyfin"),
    ("jellyfin", "plex", "stops jellyfin"),
    ("jellyfin", "navidrome", "leaves movies tv"),
    ("jellyfin", "audiobookshelf", "leaves movies tv"),
    ("jellyfin", "calibre-web", "leaves movies tv"),
    ("jellyfin", "komga", "leaves movies tv"),
    ("emby", "jellyfin", "stops emby"),
    ("emby", "plex", "stops emby"),
    ("emby", "navidrome", "leaves movies tv"),
    ("emby", "audiobookshelf", "leaves movies tv"),
    ("emby", "calibre-web", "leaves movies tv"),
    ("emby", "komga", "leaves movies tv"),
    ("plex", "jellyfin", "leaves music"),
    ("plex", "emby", "leaves music"),
    ("plex", "navidrome", "leaves movies tv"),
    ("plex", "audiobookshelf", "leaves movies tv music"),
    ("plex", "calibre-web", "leaves movies tv music"),
    ("plex", "komga", "leaves movies tv music"),
    ("navidrome", "jellyfin", "stops nothing"),
    ("navidrome", "emby", "stops nothing"),
    ("navidrome", "plex", "stops nothing"),
    ("navidrome", "audiobookshelf", "stops nothing"),
    ("navidrome", "calibre-web", "stops nothing"),
    ("navidrome", "komga", "stops nothing"),
    ("audiobookshelf", "jellyfin", "stops nothing"),
    ("audiobookshelf", "emby", "stops nothing"),
    ("audiobookshelf", "plex", "stops nothing"),
    ("audiobookshelf", "navidrome", "stops nothing"),
    ("audiobookshelf", "calibre-web", "stops nothing"),
    ("audiobookshelf", "komga", "stops nothing"),
    ("calibre-web", "jellyfin", "stops nothing"),
    ("calibre-web", "emby", "stops nothing"),
    ("calibre-web", "plex", "stops nothing"),
    ("calibre-web", "navidrome", "stops nothing"),
    ("calibre-web", "audiobookshelf", "stops nothing"),
    ("calibre-web", "komga", "stops nothing"),
    ("komga", "jellyfin", "stops nothing"),
    ("komga", "emby", "stops nothing"),
    ("komga", "plex", "stops nothing"),
    ("komga", "navidrome", "stops nothing"),
    ("komga", "audiobookshelf", "stops nothing"),
    ("komga", "calibre-web", "stops nothing"),
];

/// The plugin of the media server `id`.
pub(super) fn server(id: &str) -> Option<Installed> {
    let (_, media, by_itself) = SERVERS.into_iter().find(|(one, ..)| *one == id)?;
    let mut adapter = crate::test_support::a_placed(&format!("{id}-adapter"), &[SERVE], Some(8080));
    adapter.speaks = vec!["media.serve@1".to_owned()];
    adapter.fronts = Some(id.to_owned());
    let mut upstream = crate::test_support::a_placed(id, &[], Some(8096));
    upstream.media_types = media.iter().map(|one| (*one).to_owned()).collect();
    if by_itself {
        upstream.reached = Some(Reached::Household {
            port: 8096,
            hostname: id.to_owned(),
            group: None,
        });
    }
    Some(crate::test_support::an_installed(
        id,
        vec![adapter, upstream],
    ))
}

/// The media servers `ids`, in the order [`SERVERS`] names them.
fn servers(ids: &[&str]) -> Vec<Installed> {
    SERVERS
        .iter()
        .filter(|(one, ..)| ids.contains(one))
        .filter_map(|(one, ..)| server(one))
        .collect()
}

/// A stack whose one service asks one media server.
fn stack() -> Option<lemonfiber_manifest::Manifest> {
    written(&format!(
        "{}\n[[wiring]]\nby = \"asker\"\nasks = \"{SERVE}\"\n",
        service("asker", "")
    ))
}

/// What choosing `to` comes to over `from`, with `beside` here too: the servers out of their
/// form once it is made, or the media it is refused for.
fn comes_to(from: &str, to: &str, beside: &[&str]) -> String {
    let ids: Vec<&str> = beside.iter().copied().chain([from, to]).collect();
    let installed = servers(&ids);
    let chosen = |id: &str| Chosen::read(Some(&format!("{SERVE}={id}-adapter")));
    let Some(manifest) = stack() else {
        return "no stack".to_owned();
    };
    let service = format!("{to}-adapter");
    match substitute(&manifest, &installed, &chosen(from), SERVE, &service) {
        Err(Refused::LeavesUnserved { media, .. }) => format!("leaves {}", media.join(" ")),
        Err(other) => other.to_string(),
        Ok(_) => {
            let out: Vec<String> = replaced(&manifest, &installed, &chosen(to))
                .into_iter()
                .filter(|part| !part.ends_with("-adapter"))
                .collect();
            if out.is_empty() {
                "stops nothing".to_owned()
            } else {
                format!("stops {}", out.join(" "))
            }
        }
    }
}

#[test]
fn every_choice_beside_the_bundled_servers_stops_only_what_it_stands_in_for() {
    for (from, to, expected) in BESIDE_THE_BUNDLE {
        assert_eq!(comes_to(from, to, &BUNDLED), expected, "{from} to {to}");
    }
}

#[test]
fn every_choice_between_two_servers_alone_leaves_nothing_the_household_was_served() {
    for (from, to, expected) in ALONE {
        assert_eq!(comes_to(from, to, &[]), expected, "{from} to {to}");
    }
}

/// A server that alone serves the music runs on beside two others, chosen or not.
#[test]
fn a_server_that_alone_serves_something_runs_on_beside_the_one_chosen() {
    assert_eq!(comes_to("jellyfin", "emby", &["plex"]), "stops jellyfin");
}

/// The bundle's own media servers are what the tables take them for.
#[test]
fn the_media_servers_this_build_carries_serve_what_the_tables_say() {
    for (id, media, by_itself) in SERVERS {
        let carried = lemonfiber_bundled::PINNED
            .iter()
            .filter(|one| one.first_party.plugin.starts_with(id))
            .find_map(|one| lemonfiber_plugin::Manifest::from_toml(one.copy).ok());
        let Some(service) = carried
            .into_iter()
            .flat_map(|manifest| manifest.services)
            .find(|service| service.fronts.is_none())
        else {
            continue;
        };
        assert_eq!(service.media_types, media, "{id}");
        assert_eq!(
            service.bind == Some(lemonfiber_plugin::Bind::Lan),
            by_itself,
            "{id}"
        );
    }
    for id in BUNDLED {
        assert!(
            lemonfiber_bundled::PINNED
                .iter()
                .any(|one| one.first_party.plugin.starts_with(id)),
            "{id}"
        );
    }
}

/// The parts a choice stops are called what people call them, an adapter with its upstream.
#[test]
fn what_a_choice_stops_is_called_once_by_the_name_people_know() {
    let installed = servers(&["jellyfin", "emby"]);
    let chosen = Chosen::read(Some("media.serve=jellyfin-adapter"));
    let made = stack().and_then(|manifest| {
        substitute(&manifest, &installed, &chosen, SERVE, "emby-adapter").ok()
    });

    assert_eq!(
        made.as_ref().map(|made| made.stops.clone()),
        Some(vec!["jellyfin-adapter".to_owned(), "jellyfin".to_owned()])
    );
    assert_eq!(
        made.map(|made| (made.stops_called, made.starts_called)),
        Some((
            vec!["jellyfin the stand-in".to_owned()],
            vec!["emby the stand-in".to_owned()]
        ))
    );
}
