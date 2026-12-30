//! What a plugin can do and another service goes on doing once it is installed.

use super::serving::server;
use super::{plugin_filling, service, written, Chosen};
use crate::plugin::Installed;
use crate::wiring::{contested_by, standing_by, Candidate, StandingBy};

const FRONT: &str = "proxy.front";
const SERVE: &str = lemonfiber_contract::capabilities::media::serve::CAPABILITY;

/// A stack whose one service asks `capability`, for which the stack chose `filled_by` where
/// it chose.
fn asking(capability: &str, filled_by: Option<&str>) -> Option<lemonfiber_manifest::Manifest> {
    let choice = filled_by.map_or_else(String::new, |one| {
        format!("filled_by = \"{one}\"\nwhy = \"It is the stack's\"\n")
    });
    written(&format!(
        "{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"{capability}\"\n{choice}",
        service("asker", ""),
        service("caddy", "\"proxy.front\"")
    ))
}

/// What `adding` stands by for beside `installed`, over `chosen`.
fn beside(
    manifest: Option<&lemonfiber_manifest::Manifest>,
    installed: &[Installed],
    adding: Option<&Installed>,
    chosen: &Chosen,
) -> Option<Vec<StandingBy>> {
    manifest
        .zip(adding)
        .map(|(manifest, adding)| standing_by(manifest, installed, adding, chosen))
}

/// `candidate` standing by for `capability` while `filler` fills it, each with what people
/// call it.
fn waiting(capability: &str, candidate: (&str, &str), filler: (&str, &str)) -> StandingBy {
    let named = |(service, called): (&str, &str)| Candidate {
        service: service.to_owned(),
        called: called.to_owned(),
    };
    StandingBy {
        capability: capability.to_owned(),
        candidate: named(candidate),
        filler: named(filler),
        running: None,
    }
}

#[test]
fn a_plugin_installed_beside_the_stacks_choice_stands_by_and_contests_nothing() {
    let manifest = asking(FRONT, Some("caddy"));
    let adding = plugin_filling("traefik", "traefik", FRONT);

    let stands = beside(manifest.as_ref(), &[], Some(&adding), &Chosen::default());

    assert_eq!(
        stands,
        Some(vec![waiting(
            FRONT,
            ("traefik", "Komga"),
            ("caddy", "caddy")
        )])
    );
    assert_eq!(
        manifest.map(|manifest| contested_by(&manifest, (&[], &[]), &adding, &Chosen::default())),
        Some(Vec::new())
    );
}

#[test]
fn a_plugin_installed_beside_the_operators_choice_stands_by_for_that_one() {
    let manifest = asking(FRONT, Some("caddy"));
    let first = plugin_filling("traefik", "traefik", FRONT);
    let adding = plugin_filling("nginx", "nginx", FRONT);

    let stands = beside(
        manifest.as_ref(),
        &[first],
        Some(&adding),
        &Chosen::read(Some("proxy.front=traefik")),
    );

    assert_eq!(
        stands,
        Some(vec![waiting(
            FRONT,
            ("nginx", "Komga"),
            ("traefik", "Komga")
        )])
    );
}

#[test]
fn a_plugin_nothing_was_chosen_over_stands_by_for_nothing() {
    let manifest = asking(FRONT, None);
    let adding = plugin_filling("traefik", "traefik", FRONT);

    assert_eq!(
        beside(manifest.as_ref(), &[], Some(&adding), &Chosen::default()),
        Some(Vec::new())
    );
}

#[test]
fn only_a_media_server_that_could_be_chosen_stands_by() {
    let manifest = asking(SERVE, Some("jellyfin-adapter"));
    let installed: Vec<Installed> = server("jellyfin").into_iter().collect();
    let stands = |id: &str| {
        beside(
            manifest.as_ref(),
            &installed,
            server(id).as_ref(),
            &Chosen::default(),
        )
    };

    assert_eq!(stands("navidrome"), Some(Vec::new()));
    assert_eq!(
        stands("emby"),
        Some(vec![waiting(
            SERVE,
            ("emby-adapter", "emby the stand-in"),
            ("jellyfin-adapter", "jellyfin the stand-in")
        )])
    );
}

/// What only lemonfiber asks of one is no different: the stack's guard goes on guarding, and
/// the second is said to do nothing until it is chosen.
#[test]
fn a_second_stream_guard_stands_by_for_the_one_the_stack_chose_and_contests_nothing() {
    let guard = lemonfiber_contract::capabilities::stream::guard::CAPABILITY;
    let manifest = written(&format!(
        "{}\n[[wiring]]\nby = \"lemonfiber\"\nasks = \"{guard}\"\nfilled_by = \"door\"\n\
         why = \"It is the stack's\"\n",
        service("door", &format!("\"{guard}\""))
    ));
    let adding = plugin_filling("another", "another-guard", guard);

    assert_eq!(
        beside(manifest.as_ref(), &[], Some(&adding), &Chosen::default()),
        Some(vec![waiting(
            guard,
            ("another-guard", "Komga"),
            ("door", "door")
        )])
    );
    assert_eq!(
        manifest.zip(adding).map(|(manifest, adding)| contested_by(
            &manifest,
            (&[], &[]),
            &adding,
            &Chosen::default()
        )),
        Some(Vec::new())
    );
}
