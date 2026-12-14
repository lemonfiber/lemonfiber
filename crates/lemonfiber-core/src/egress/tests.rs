use std::collections::BTreeMap;

use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};

use super::{hosts, is_open, of, said, Unegressed, OPEN};
use crate::ports::service::RouteOut;

fn host(name: &str) -> Host {
    Host {
        host: name.to_owned(),
        read_from: vec!["server/index.ts:1".to_owned()],
    }
}

fn seerr() -> Egress {
    Egress {
        hosts: vec![host("api.themoviedb.org")],
        opens: vec![
            Opens {
                name: "Image cache".to_owned(),
                hosts: vec![host("image.tmdb.org"), host("api.themoviedb.org")],
                settings: vec!["seerr:image_cache".to_owned()],
                plex_link: None,
            },
            Opens {
                name: "TheTVDB".to_owned(),
                hosts: vec![host("api4.thetvdb.com")],
                settings: vec!["seerr:image_cache".to_owned(), "seerr:tvdb".to_owned()],
                plex_link: None,
            },
            Opens {
                name: "Plex sign-in".to_owned(),
                hosts: vec![host("plex.tv")],
                settings: Vec::new(),
                plex_link: Some("owner".to_owned()),
            },
        ],
        read_at: None,
    }
}

fn set(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let values: BTreeMap<String, String> = values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| values.get(name).cloned()
}

#[test]
fn an_egress_is_named_for_its_service() {
    assert_eq!(of("seerr"), "seerr-egress");
}

#[test]
fn only_the_hosts_always_reached_are_handed_while_nothing_opens_more() {
    assert_eq!(hosts(&seerr(), &set(&[])), "api.themoviedb.org");
    assert_eq!(
        hosts(&seerr(), &set(&[("seerr:image_cache", "off")])),
        "api.themoviedb.org"
    );
}

#[test]
fn an_opens_is_open_only_where_every_setting_it_names_is_on() {
    assert_eq!(
        hosts(&seerr(), &set(&[("seerr:image_cache", OPEN)])),
        "api.themoviedb.org,image.tmdb.org"
    );
    assert_eq!(
        hosts(&seerr(), &set(&[("seerr:image_cache", " Yes ")])),
        "api.themoviedb.org,image.tmdb.org"
    );
    assert_eq!(
        hosts(&seerr(), &set(&[("seerr:tvdb", OPEN)])),
        "api.themoviedb.org"
    );
    assert_eq!(
        hosts(
            &seerr(),
            &set(&[("seerr:image_cache", OPEN), ("seerr:tvdb", OPEN)])
        ),
        "api.themoviedb.org,api4.thetvdb.com,image.tmdb.org"
    );
}

#[test]
fn an_opens_naming_a_plex_link_mode_is_open_only_while_the_link_is_in_it() {
    let egress = seerr();
    let Some(plex) = egress.opens.iter().find(|opens| opens.plex_link.is_some()) else {
        unreachable!("the fixture opens one set of hosts with the Plex link");
    };
    assert!(!is_open(plex, &set(&[])));
    assert!(!is_open(
        plex,
        &set(&[(crate::plex_link::SETTING, "fronted")])
    ));
    assert!(is_open(plex, &set(&[(crate::plex_link::SETTING, "owner")])));
    assert_eq!(
        hosts(&seerr(), &set(&[(crate::plex_link::SETTING, "owner")])),
        "api.themoviedb.org,plex.tv"
    );
}

#[test]
fn each_reason_a_service_is_left_without_its_egress_names_it() {
    for (unegressed, said) in [
        (Unegressed::Taken, "named seerr-egress"),
        (Unegressed::Unpinned, "pins no image"),
        (Unegressed::Unaddressed, "host are not known"),
    ] {
        let why = unegressed.why("seerr");
        assert!(why.starts_with("seerr declares egress"), "{why}");
        assert!(why.contains(said), "{why}");
    }
}

#[test]
fn a_route_is_said_by_its_proxy_and_the_hosts_reached_through_it_and_without_it() {
    let route = RouteOut {
        proxy: Some("http://seerr-egress:3128".to_owned()),
        carried: ["api.themoviedb.org".to_owned()].into(),
        direct: ["plex.tv".to_owned(), "seerr-adapter".to_owned()].into(),
    };

    assert_eq!(
        said(&route),
        "through http://seerr-egress:3128 to api.themoviedb.org, and directly to plex.tv, \
         seerr-adapter"
    );
    assert_eq!(
        said(&RouteOut::default()),
        "through no proxy to no host, and directly to no host"
    );
}
