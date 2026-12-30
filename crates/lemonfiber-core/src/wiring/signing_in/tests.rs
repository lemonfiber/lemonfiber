use lemonfiber_contract::capabilities::{identity::source, request::intake};
use lemonfiber_manifest::Manifest;

use super::{in_use, parted, unknown};
use crate::plugin::{Asking, Installed};
use crate::test_support::{a_placed, an_installed};
use crate::wiring::{settle, substitute, unfilled, Chosen, Fillers, Instead, Reaches, Wired};

/// A media server's plugin: its adapter, `<id>-adapter`, and the server `id` answering in the
/// API of its own name.
fn a_server(id: &str) -> Installed {
    let mut adapter = a_placed(&format!("{id}-adapter"), &[source::CAPABILITY], Some(8080));
    adapter.speaks = vec![format!("{}@1", source::CAPABILITY)];
    adapter.fronts = Some(id.to_owned());
    let mut upstream = a_placed(id, &[], Some(8096));
    upstream.native = Some(id.to_owned());
    an_installed(id, vec![adapter, upstream])
}

/// A request service's plugin: its adapter, `<id>-adapter`, saying it signs a household in
/// through each of `through` where any are given, and the service `id` asking for the media
/// server.
fn a_request_service(id: &str, through: Option<&[&str]>) -> Installed {
    let mut adapter = a_placed(&format!("{id}-adapter"), &[intake::CAPABILITY], Some(8080));
    adapter.speaks = vec![format!("{}@1", intake::CAPABILITY)];
    adapter.fronts = Some(id.to_owned());
    adapter.signs_in_through =
        through.map(|named| named.iter().map(|one| (*one).to_owned()).collect());
    let mut upstream = a_placed(id, &[], Some(5055));
    upstream.asks = vec![Asking {
        capability: source::CAPABILITY.to_owned(),
        each: false,
        native: None,
        files: None,
        media_types: Vec::new(),
    }];
    let mut installed = an_installed(id, vec![adapter, upstream]);
    installed.forms = vec!["library".to_owned()];
    installed
}

/// A stack with one service that has nothing to do with any of it.
fn stack() -> Option<Manifest> {
    super::super::tests::written(&super::super::tests::service("asker", ""))
}

/// Emby and Jellyfin beside `requests`, `server` chosen as the household's.
fn wired(requests: &[Installed], server: &str) -> Option<(Vec<Installed>, Vec<Wired>, Chosen)> {
    let installed: Vec<_> = [a_server("jellyfin"), a_server("emby")]
        .into_iter()
        .chain(requests.iter().cloned())
        .collect();
    let chosen = Chosen::default()
        .recorded(&Chosen::default().with(source::CAPABILITY, &format!("{server}-adapter")));
    let settled = settle(&stack()?, &installed, &chosen);
    Some((installed, settled, chosen))
}

/// The choice of `service` for `capability`.
fn choice(capability: &str, service: &str) -> Instead {
    Instead {
        capability: capability.to_owned(),
        service: service.to_owned(),
    }
}

/// **Nobody can ask, and everything else goes on reaching the media server.** The request
/// service's ask is said to be unfilled, while what an invitation looks the server up by, and
/// the request service's own link, stay as they are.
#[test]
fn an_invitation_still_finds_the_media_server_the_request_service_cannot_sign_in_through() {
    let requests = [a_request_service("ombi", Some(&["jellyfin"]))];
    let (Some((installed, settled, chosen)), Some(manifest)) = (wired(&requests, "emby"), stack())
    else {
        unreachable!("the stack reads");
    };

    let said = parted(&installed, &settled, None);

    assert_eq!(
        said.as_ref().map(ToString::to_string).as_deref(),
        Some("ombi asks for identity.source in jellyfin and nothing filling it talks jellyfin")
    );
    assert_eq!(
        said.and_then(|one| one.instead),
        Some(vec![choice(source::CAPABILITY, "jellyfin-adapter")])
    );
    assert_eq!(unfilled(&settled), Vec::new());
    assert!(settled.iter().any(|one| one.by == "ombi"
        && matches!(&one.reaches, Reaches::Asked { services, .. } if services.contains(&"emby-adapter".to_owned()))));
    assert_eq!(
        Fillers::of(&manifest, &installed, &chosen, None)
            .filling(source::CAPABILITY)
            .map(|(filler, _)| filler.id.clone()),
        Some("emby-adapter".to_owned())
    );
}

#[test]
fn a_media_server_the_request_service_names_parts_nothing() {
    for through in [&["emby"][..], &["jellyfin", "emby"]] {
        let said = wired(&[a_request_service("seerr", Some(through))], "emby")
            .map(|(installed, settled, _)| parted(&installed, &settled, None));

        assert_eq!(said, Some(None), "{through:?}");
    }
}

/// **The choice says it before it is made**, with each way out but the one it takes the
/// place of, which still fills it.
#[test]
fn choosing_a_media_server_the_request_service_does_not_name_says_so_and_what_fits() {
    let requests = [a_request_service("ombi", Some(&["jellyfin"]))];
    let (Some((mut installed, _, chosen)), Some(manifest)) =
        (wired(&requests, "jellyfin"), stack())
    else {
        unreachable!("the stack reads");
    };
    let choosing = |installed: &[Installed]| {
        substitute(
            &manifest,
            installed,
            &chosen,
            source::CAPABILITY,
            "emby-adapter",
        )
        .map(|made| {
            made.leaves_unfilled
                .into_iter()
                .map(|one| (one.by, one.instead))
                .collect::<Vec<_>>()
        })
    };

    assert_eq!(
        choosing(&installed),
        Ok(vec![("ombi".to_owned(), Some(Vec::new()))])
    );

    installed.push(a_request_service("seerr", Some(&["jellyfin", "emby"])));
    let chosen = chosen.recorded(&chosen.with(intake::CAPABILITY, "ombi-adapter"));
    let said = substitute(
        &manifest,
        &installed,
        &chosen,
        source::CAPABILITY,
        "emby-adapter",
    )
    .map(|made| made.leaves_unfilled);
    assert_eq!(
        said.map(|left| left.into_iter().filter_map(|one| one.instead).collect()),
        Ok(vec![vec![choice(intake::CAPABILITY, "seerr-adapter")]])
    );
}

#[test]
fn a_request_service_that_names_none_is_not_known_and_parts_nothing() {
    let said = wired(&[a_request_service("ombi", None)], "emby").map(|(installed, settled, _)| {
        (
            parted(&installed, &settled, None),
            unknown(&installed, &settled).is_some(),
        )
    });
    assert_eq!(said, Some((None, true)));

    let known = wired(&[a_request_service("ombi", Some(&["emby"]))], "emby")
        .map(|(installed, settled, _)| unknown(&installed, &settled));
    assert_eq!(known, Some(None));
}

/// `wired`, every ask for `capability` reaching each of `services`.
fn reaching(mut wired: Vec<Wired>, capability: &str, services: &[&str]) -> Vec<Wired> {
    for one in &mut wired {
        if let Reaches::Asked {
            capability: asked,
            services: reached,
            ..
        } = &mut one.reaches
        {
            if asked == capability {
                *reached = services.iter().map(|one| (*one).to_owned()).collect();
            }
        }
    }
    wired
}

/// Two request services at once, or no one media server, parts nothing and leaves nothing to
/// say of who signs in.
#[test]
fn nothing_is_parted_where_no_one_service_fills_either_ask() {
    let requests = [a_request_service("ombi", Some(&["jellyfin"]))];
    let Some((installed, settled, _)) = wired(&requests, "emby") else {
        unreachable!("the stack reads");
    };
    assert!(parted(&installed, &settled, None).is_some());

    let both = reaching(
        settled.clone(),
        intake::CAPABILITY,
        &["ombi-adapter", "seerr-adapter"],
    );
    assert_eq!(parted(&installed, &both, None), None);
    assert_eq!(unknown(&installed, &both), None);

    let nobody = reaching(settled.clone(), source::CAPABILITY, &[]);
    assert_eq!(parted(&installed, &nobody, None), None);

    let unasked: Vec<Wired> = settled.into_iter().filter(|one| one.by != "ombi").collect();
    assert_eq!(parted(&installed, &unasked, None), None);
}

/// A request service in none of the forms that run is not in use; where nothing is known to
/// run, before the first start or without the engine, it counts as one that is.
#[test]
fn a_request_service_is_in_use_where_one_of_its_forms_runs() {
    let Some((installed, settled, _)) =
        wired(&[a_request_service("ombi", Some(&["jellyfin"]))], "emby")
    else {
        unreachable!("the stack reads");
    };
    let using = |running: &[&str]| {
        let running: Vec<String> = running.iter().map(|form| (*form).to_owned()).collect();
        in_use(&installed, &settled, &running)
    };

    assert!(using(&["tv", "library"]));
    assert!(!using(&["tv"]));
    assert!(using(&[]));
}

/// The media servers a manifest may name are the ones lemonfiber knows an API of.
#[test]
fn the_media_servers_a_manifest_may_name_are_those_lemonfiber_knows() {
    assert_eq!(
        lemonfiber_plugin::MEDIA_SERVERS,
        [
            lemonfiber_manifest::ApiKind::Jellyfin.name(),
            crate::app::gating::EMBY_API,
            crate::plex_link::API,
        ]
    );
}
