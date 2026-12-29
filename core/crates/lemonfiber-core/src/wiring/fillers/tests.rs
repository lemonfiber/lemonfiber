use super::{Address, Fillers};
use crate::origin::Origin;
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

/// Where the stack these read is written to disk.
fn project() -> &'static std::path::Path {
    std::path::Path::new("/opt/lemonfiber/stack")
}

/// The shipped stack's asks, answered against `installed` with `chosen`, with the stack's
/// services changed by `changing` first.
fn shipped(
    installed: &[crate::plugin::Installed],
    chosen: &Chosen,
    changing: impl FnOnce(&mut lemonfiber_manifest::Manifest),
) -> Fillers {
    crate::test_support::stack()
        .manifest()
        .map(|mut manifest| {
            changing(&mut manifest);
            Fillers::of(&manifest, installed, chosen, Some(project()))
        })
        .unwrap_or_default()
}

/// A Usenet client a plugin brought.
fn usenet_stand_in(listens: Option<u16>) -> crate::plugin::Placed {
    a_placed("nzbget", &["download.usenet"], listens)
}

/// A service saying nothing of where it listens is reached on the port it publishes, the
/// stack's own and a plugin's alike, and one with neither is reached nowhere.
#[test]
fn a_service_saying_nowhere_it_listens_is_reached_on_the_port_it_publishes() {
    let mut published = a_placed("reader", &[], Some(8083));
    published.listens = None;
    let mut nowhere = a_placed("quiet", &[], None);
    nowhere.reached = None;
    let fillers = shipped(
        &[an_installed("books", vec![published, nowhere])],
        &Chosen::default(),
        |manifest| {
            for service in &mut manifest.services {
                if service.id == "sabnzbd" {
                    service.listens = None;
                    service.port = Some(8085);
                }
            }
        },
    );
    let port = |id: &str| {
        fillers
            .service(id)
            .map(|one| one.address.as_ref().map(|at| at.port))
    };

    assert_eq!(port("reader"), Some(Some(8083)));
    assert_eq!(port("sabnzbd"), Some(Some(8085)));
    assert_eq!(port("quiet"), Some(None));
}

/// Each of the stack's services is reached at its own id on the port it says it listens
/// on, not the one it publishes — and the torrent client at the tunnel whose network it
/// shares.
#[test]
fn a_stack_service_is_reached_where_it_says_it_listens() {
    let fillers = shipped(&[], &Chosen::default(), |_| ());

    let usenet = fillers.service("sabnzbd");
    assert_eq!(
        usenet.and_then(|one| one.address.clone()),
        Some(Address {
            host: "sabnzbd".to_owned(),
            port: 8080
        })
    );
    assert_eq!(usenet.and_then(|one| one.published), Some(8085));
    assert_eq!(usenet.map(|one| one.origin.clone()), Some(Origin::Bundled));
    assert_eq!(
        fillers
            .service("qbittorrent")
            .and_then(|one| one.address.clone()),
        Some(Address {
            host: "gluetun".to_owned(),
            port: 8081
        })
    );
    assert_eq!(
        fillers.service("recyclarr").map(|one| one.address.clone()),
        Some(None),
        "a service that says nowhere it listens has no address"
    );
}

/// A service waiting on another that is no tunnel is reached at its own id.
#[test]
fn a_service_waiting_on_something_other_than_a_tunnel_is_reached_at_its_own_id() {
    let fillers = shipped(&[], &Chosen::default(), |manifest| {
        for service in &mut manifest.services {
            if service.id == "sabnzbd" {
                service.depends_on = vec!["prowlarr".to_owned()];
            }
        }
    });

    assert_eq!(
        fillers
            .service("sabnzbd")
            .and_then(|one| one.address.as_ref())
            .map(|at| at.host.as_str()),
        Some("sabnzbd")
    );
}

/// Every ask the stack declares is answered, and so is the torrent client's of the guard
/// whose network it runs inside, and a link kept to a named service is not an ask. The
/// core's own asks are beside them.
#[test]
fn every_ask_the_stack_declares_is_answered_and_no_link_by_name() {
    let mut asks = 0;
    let fillers = shipped(&[], &Chosen::default(), |manifest| {
        asks = manifest
            .wirings
            .iter()
            .filter(|wiring| wiring.asks.is_some())
            .count();
    });

    assert!(asks > 0, "the shipped stack asks for something");
    assert_eq!(
        fillers
            .asks()
            .iter()
            .filter(|ask| ask.by != crate::PRODUCT)
            .count(),
        asks + 1
    );
    let unanswered: Vec<(&str, &str)> = fillers
        .asks()
        .iter()
        .filter(|ask| ask.fillers.is_empty())
        .map(|ask| (ask.by.as_str(), ask.capability.as_str()))
        .collect();
    assert_eq!(unanswered, Vec::new());
}

/// A plugin's service is reached at its own id, carries the plugin it came from, and
/// reads its credential from beneath its own directory — and it answers an ask it was
/// chosen for.
#[test]
fn a_plugins_service_is_reached_at_its_own_id_and_answers_where_chosen() {
    let installed: Vec<crate::plugin::Installed> = crate::test_support::adapted::installed_parts()
        .into_iter()
        .chain([an_installed("nzbget", vec![usenet_stand_in(Some(6789))])])
        .collect();
    let fillers = shipped(
        &installed,
        &Chosen::read(Some("download.usenet=nzbget")),
        |_| (),
    );

    let stand_in = fillers.service("nzbget");
    assert_eq!(
        stand_in.and_then(|one| one.address.clone()),
        Some(Address {
            host: "nzbget".to_owned(),
            port: 6789
        })
    );
    assert_eq!(
        stand_in.map(|one| one.origin.clone()),
        Some(Origin::Plugin {
            named: "nzbget".to_owned()
        })
    );
    let asking = fillers
        .asks()
        .iter()
        .filter(|ask| ask.capability == "download.usenet")
        .count();
    let answering: Vec<&str> = fillers
        .asks()
        .iter()
        .filter(|ask| ask.capability == "download.usenet")
        .flat_map(|ask| ask.fillers.iter().map(|one| one.id.as_str()))
        .collect();
    assert!(
        asking > 0,
        "a part the bundle installs asks for a usenet client"
    );
    assert_eq!(answering, vec!["nzbget"; asking]);
}

/// A plugin's service recorded before names were kept is called by its id, and one that
/// says nowhere it listens has no address.
#[test]
fn a_plugins_service_with_no_name_or_port_is_called_by_its_id_and_reached_nowhere() {
    let mut unnamed = usenet_stand_in(None);
    unnamed.name = String::new();
    let fillers = shipped(
        &[an_installed("nzbget", vec![unnamed])],
        &Chosen::default(),
        |_| (),
    );

    let stand_in = fillers.service("nzbget");
    assert_eq!(stand_in.map(|one| one.name.as_str()), Some("nzbget"));
    assert_eq!(stand_in.map(|one| one.address.clone()), Some(None));
}

/// A stack service's credential is kept under its own id; a plugin's in a namespace of
/// its own, so a plugin cannot name its way onto the stack's.
#[test]
fn a_plugins_credential_is_kept_apart_from_the_stacks() {
    let installed = [an_installed(
        "namesake",
        vec![a_placed("qbittorrent-two", &[], None)],
    )];
    let fillers = shipped(&installed, &Chosen::default(), |_| ());
    let setting = |id: &str| {
        fillers
            .service(id)
            .and_then(|one| fillers.setting(one, crate::config::PASSWORD_SUFFIX))
    };

    assert_eq!(
        setting("qbittorrent").as_deref(),
        Some("DOWNLOAD_TORRENT_PASSWORD")
    );
    assert_eq!(
        setting("qbittorrent-two").as_deref(),
        Some("PLUGIN_NAMESAKE_QBITTORRENT__TWO_PASSWORD")
    );
}

/// Two services whose ids run into each other's endings never share a setting: `a-api`
/// holding a key and `a` holding its API key are kept apart.
#[test]
fn a_plugin_id_running_into_the_ending_of_another_is_kept_apart() {
    let installed = [an_installed(
        "first",
        vec![a_placed("a", &[], None), a_placed("a-api", &[], None)],
    )];
    let fillers = shipped(&installed, &Chosen::default(), |_| ());
    let spelled = |id: &str, holds: &str| {
        fillers
            .service(id)
            .and_then(|one| fillers.spelled(one, holds))
            .unwrap_or_default()
    };

    assert_eq!(spelled("a", "_API_KEY"), "PLUGIN_FIRST_A_API_KEY");
    assert_eq!(spelled("a-api", "_KEY"), "PLUGIN_FIRST_A__API_KEY");
    assert_ne!(spelled("a", "_API_KEY"), spelled("a-api", "_KEY"));
}

/// A service of one plugin and a service of the same id another plugin brings later are
/// two services, and a credential the first was given is never the second's.
#[test]
fn a_service_of_the_same_id_from_another_plugin_is_kept_apart() {
    let first = [an_installed("first", vec![a_placed("x", &[], None)])];
    let second = [an_installed("second", vec![a_placed("x", &[], None)])];
    let setting = |installed: &[crate::plugin::Installed]| {
        let fillers = shipped(installed, &Chosen::default(), |_| ());
        fillers
            .service("x")
            .and_then(|one| fillers.setting(one, crate::config::PASSWORD_SUFFIX))
    };

    assert_eq!(setting(&first).as_deref(), Some("PLUGIN_FIRST_X_PASSWORD"));
    assert_eq!(
        setting(&second).as_deref(),
        Some("PLUGIN_SECOND_X_PASSWORD")
    );
}

/// A plugin's id may run on into its service's, and the two are still told apart where
/// the plugin's id stops.
#[test]
fn a_plugin_id_running_into_its_services_is_kept_apart() {
    let spelled = |plugin: &str, id: &str| {
        crate::config::for_plugin(plugin, id, crate::config::PASSWORD_SUFFIX)
    };
    assert_eq!(spelled("a-", "b"), "PLUGIN_A___B_PASSWORD");
    assert_ne!(spelled("a-", "b"), spelled("a", "b"));
    assert_ne!(spelled("a-b", "c"), spelled("a", "b-c"));
}

/// Every ending a credential takes is one `_` and then a letter, which is what lets a
/// plugin's setting be read back into the id and the ending it was made of.
#[test]
fn every_credential_ending_is_one_underscore_and_then_a_letter() {
    for suffix in crate::config::CREDENTIAL_SUFFIXES {
        let mut chars = suffix.chars();
        assert_eq!(chars.next(), Some('_'), "{suffix}");
        assert!(
            chars.next().is_some_and(|c| c.is_ascii_alphabetic()),
            "{suffix}"
        );
    }
}

/// A plugin's setting is refused where another service here takes the same name for any
/// credential, where it would end in anything but a credential's ending, and never for
/// the stack's own.
#[test]
fn a_plugin_setting_another_service_takes_is_refused() {
    // Written alike once case and `-` or `_` are set aside, as a record kept before
    // that was refused at install may still be.
    let installed = [
        an_installed(
            "first",
            vec![
                a_placed("kept-one", &[], None),
                a_placed("kept_one", &[], None),
            ],
        ),
        an_installed("third", vec![a_placed("apart", &[], None)]),
    ];
    let fillers = shipped(&installed, &Chosen::default(), |_| ());
    let setting = |id: &str, holds: &str| {
        fillers
            .service(id)
            .and_then(|one| fillers.setting(one, holds))
    };

    assert_eq!(setting("kept-one", crate::config::PASSWORD_SUFFIX), None);
    assert_eq!(setting("kept_one", crate::config::PASSWORD_SUFFIX), None);
    assert_eq!(setting("apart", "_KEY"), None);
    assert_eq!(
        setting("apart", crate::config::PASSWORD_SUFFIX).as_deref(),
        Some("PLUGIN_THIRD_APART_PASSWORD")
    );
    assert_eq!(
        setting("sonarr", "_KEY").as_deref(),
        Some("LIBRARY_CURATE_TV_KEY")
    );
}

/// The gate lets a credential reach the stack's own services, the owner's own plugin, and
/// a first-party plugin from the stack or another first-party plugin; nothing else.
#[test]
fn a_credential_crosses_to_the_stack_its_own_plugin_and_first_party_alone() {
    use super::Holder::{FirstParty, Nobody, Stack, ThirdParty};

    for (owner, recipient, crosses) in [
        (Stack, Stack, true),
        (ThirdParty("plex"), Stack, true),
        (Nobody, Stack, true),
        (Stack, FirstParty("bazarr"), true),
        (FirstParty("sonarr"), FirstParty("bazarr"), true),
        (FirstParty("bazarr"), FirstParty("bazarr"), true),
        (ThirdParty("plex"), ThirdParty("plex"), true),
        (ThirdParty("plex"), FirstParty("bazarr"), false),
        (FirstParty("sonarr"), ThirdParty("plex"), false),
        (Stack, ThirdParty("plex"), false),
        (ThirdParty("emby"), ThirdParty("plex"), false),
        (Stack, Nobody, false),
        (Nobody, Nobody, false),
    ] {
        assert_eq!(
            super::crosses(owner, recipient),
            crosses,
            "{owner:?} to {recipient:?}"
        );
    }
}

/// A plugin's service is first-party only where the build trusts the plugin by id and
/// manifest, and the stack's own and an unnamed origin are never a plugin.
#[test]
fn a_plugins_service_holds_as_first_party_only_where_the_build_trusts_it() {
    let mut installed = crate::test_support::an_installed(
        "bazarr",
        vec![crate::test_support::a_placed("subber", &[], Some(6767))],
    );
    installed.manifest = "ab12".to_owned();
    installed.tree = crate::test_support::A_TREE.to_owned();
    let trusted = [crate::plugin::first_party::FirstParty {
        plugin: "bazarr",
        manifest: "ab12",
        tree: crate::test_support::A_TREE,
    }];
    let holder = |trusted: &[crate::plugin::first_party::FirstParty]| {
        let fillers = crate::test_support::stack()
            .manifest()
            .map(|manifest| {
                super::Fillers::trusting(
                    &manifest,
                    std::slice::from_ref(&installed),
                    &super::super::Chosen::default(),
                    None,
                    trusted,
                )
            })
            .unwrap_or_default();
        fillers
            .service("subber")
            .map(|one| format!("{:?}", one.holder()))
    };

    assert_eq!(holder(&trusted), Some("FirstParty(\"bazarr\")".to_owned()));
    assert_eq!(holder(&[]), Some("ThirdParty(\"bazarr\")".to_owned()));

    let shipped = crate::test_support::stack()
        .manifest()
        .map(|manifest| super::Fillers::of(&manifest, &[], &super::super::Chosen::default(), None))
        .unwrap_or_default();
    let Some(mut unnamed) = shipped.services().next().cloned() else {
        unreachable!("the stack ships a service")
    };
    assert_eq!(unnamed.holder(), super::Holder::Stack);
    unnamed.origin = Origin::Operator;
    assert_eq!(unnamed.holder(), super::Holder::Nobody);
}

/// The stack's jellyfin as a first-party plugin's service that replaces it, or as one
/// that is not first-party, saying the same.
fn a_jellyfin_standing_in(trusted: bool) -> super::Fillers {
    let mut replacing = crate::test_support::a_placed("jellyfin", &[], Some(8096));
    replacing.replaces = Some("jellyfin".to_owned());
    let mut installed = crate::test_support::an_installed("jellyfin", vec![replacing]);
    installed.manifest = "ab12".to_owned();
    installed.tree = crate::test_support::A_TREE.to_owned();
    let set = [crate::plugin::first_party::FirstParty {
        plugin: "jellyfin",
        manifest: "ab12",
        tree: crate::test_support::A_TREE,
    }];
    let trusting: &[crate::plugin::first_party::FirstParty] = if trusted { &set } else { &[] };
    crate::test_support::stack()
        .manifest()
        .map(|manifest| {
            super::Fillers::trusting(
                &manifest,
                std::slice::from_ref(&installed),
                &super::super::Chosen::default(),
                None,
                trusting,
            )
        })
        .unwrap_or_default()
}

/// A first-party service standing in for the stack's keeps the stack's credential names
/// and the links by name to it, and is the one service of that id the core reaches.
#[test]
fn a_first_party_service_standing_in_keeps_the_stacks_names_and_links() {
    let fillers = a_jellyfin_standing_in(true);
    let jellyfin: Vec<_> = fillers
        .services()
        .filter(|one| one.id == "jellyfin")
        .collect();
    assert_eq!(jellyfin.len(), 1);
    assert!(jellyfin.iter().all(|one| one.stands_in()));
    assert_eq!(
        fillers
            .service("jellyfin")
            .and_then(|one| fillers.setting(one, crate::config::ADMIN_PASSWORD_SUFFIX))
            .as_deref(),
        Some("IDENTITY_SOURCE_ADMIN_PASSWORD")
    );
    assert!(fillers
        .named_by("decline")
        .is_some_and(|one| one.brought_by() == Some("jellyfin")));
}

/// A service that is not first-party saying it replaces the stack's stands in for
/// nothing: the stack's service stays, and the links by name reach it alone.
#[test]
fn a_service_not_first_party_stands_in_for_nothing() {
    let fillers = a_jellyfin_standing_in(false);
    assert!(fillers.services().all(|one| !one.stands_in()));
    assert!(fillers
        .named_by("decline")
        .is_some_and(|one| one.brought_by().is_none()));
    let endings = crate::config::CREDENTIAL_SUFFIXES;
    let names = |brought: bool| -> Vec<String> {
        fillers
            .services()
            .filter(|one| one.brought_by().is_some() == brought)
            .flat_map(|one| {
                endings
                    .iter()
                    .filter_map(|ending| fillers.setting(one, ending))
            })
            .collect()
    };
    let (plugins, stacks) = (names(true), names(false));
    assert!(!plugins.is_empty() && !stacks.is_empty());
    assert!(
        plugins
            .iter()
            .all(|name| name.starts_with(crate::config::PLUGIN_SETTING) && !stacks.contains(name)),
        "a service not first-party is named in its plugin's namespace and holds none of the \
         stack's names: {plugins:?}"
    );
    assert!(stacks.contains(&"IDENTITY_SOURCE_ADMIN_PASSWORD".to_owned()));
}

mod filling;
mod fronting;
mod via;

impl super::Fillers {
    /// The services `services` alone, asking nothing and linking nothing by name.
    pub(crate) fn holding(services: Vec<super::Filler>) -> Self {
        Self {
            services,
            ..Self::default()
        }
    }

    /// These fillers making `asks`.
    pub(crate) fn asking(self, asks: Vec<super::Ask>) -> Self {
        Self { asks, ..self }
    }

    /// These fillers with every ask made a second time.
    pub(crate) fn asked_again(mut self) -> Self {
        let again = self.asks.clone();
        self.asks.extend(again);
        self
    }
}

/// A plugin's service inside the network of the guard the operator chose over the stack's
/// is reached at that guard.
#[test]
fn a_service_inside_the_guard_the_operator_chose_is_reached_at_that_guard() {
    let mut client = a_placed("client", &["subtitles.fetch"], Some(6767));
    client.fields.network = Some(lemonfiber_manifest::container::Network {
        via: Some(lemonfiber_manifest::container::EGRESS_GUARD.to_owned()),
        fenced: false,
        internal: false,
        egress_for: None,
        fronted: false,
    });
    let rival = a_placed(
        "rival-guard",
        &[lemonfiber_manifest::container::EGRESS_GUARD],
        None,
    );
    let fillers = shipped(
        &[
            an_installed("client", vec![client]),
            an_installed("rival", vec![rival]),
        ],
        &Chosen::read(Some("network.egress-guard=rival-guard")),
        |_| (),
    );

    assert_eq!(
        fillers
            .service("client")
            .and_then(|one| one.address.as_ref())
            .map(|address| address.host.as_str()),
        Some("rival-guard")
    );
}

/// A part installed from another copy than the one trusted keeps the place, the names and
/// the links of the stack's service, and is handed what a third-party plugin is.
#[test]
fn a_part_from_another_copy_stands_in_and_is_trusted_as_a_third_party() {
    let mut replacing = crate::test_support::a_placed("jellyfin", &[], Some(8096));
    replacing.replaces = Some("jellyfin".to_owned());
    let installed = crate::test_support::an_installed("jellyfin", vec![replacing]);
    let set = [crate::plugin::first_party::FirstParty {
        plugin: "jellyfin",
        manifest: "cd34",
        tree: crate::test_support::A_TREE,
    }];
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| {
            super::Fillers::trusting(
                &manifest,
                &[installed],
                &super::super::Chosen::default(),
                None,
                &set,
            )
        })
        .unwrap_or_default();

    let jellyfin: Vec<_> = fillers
        .services()
        .filter(|one| one.id == "jellyfin")
        .collect();
    assert_eq!(jellyfin.len(), 1);
    assert!(jellyfin
        .iter()
        .all(|one| { one.stands_in() && one.holder() == super::Holder::ThirdParty("jellyfin") }));
}
