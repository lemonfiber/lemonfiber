//! The capabilities of the parts the bundle carries, as the embedded stack's services
//! provide and ask them.
//!
//! Every part the bundle carries fills one, but one the stack runs only at the times its
//! schedule names, which fills nothing until it moves, and the services that reach those parts ask
//! for them: each service given a household hostname asks the proxy and each service
//! whose dashboard panel reads it asks the dashboard, from its plugin where the bundle
//! installs it, the request service asks the gate, and the gate and decline ask what they
//! act on. The core asks quality sync, archive extraction, the stream guard and
//! decline over their contracts, so no service asks those.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

/// The embedded stack.
fn stack() -> Manifest {
    Manifest::from_toml(lemonfiber_bundled::STACK)
        .unwrap_or_else(|why| unreachable!("the embedded stack does not read: {why}"))
}

/// Every service of the embedded stack that provides `capability`.
fn providers(manifest: &Manifest, capability: &str) -> Vec<String> {
    manifest
        .services
        .iter()
        .filter(|service| service.provides.iter().any(|named| named == capability))
        .map(|service| service.id.clone())
        .collect()
}

/// Every service of the embedded stack that asks `capability`, with whether it asks each.
fn askers(manifest: &Manifest, capability: &str) -> BTreeSet<(String, bool)> {
    manifest
        .wirings
        .iter()
        .filter(|wiring| wiring.asks.as_deref() == Some(capability))
        .map(|wiring| (wiring.by.clone(), wiring.each))
        .collect()
}

/// The asks named, each of one filler.
fn once(by: &[&str]) -> BTreeSet<(String, bool)> {
    by.iter().map(|one| ((*one).to_owned(), false)).collect()
}

#[test]
fn each_part_fills_the_capability_it_is_the_bundled_claimant_of() {
    let manifest = stack();
    for (capability, service) in [
        ("proxy.front", "caddy"),
        ("dashboard.show", "homepage"),
        ("archive.extract", "unpackerr"),
        ("stream.guard", "door"),
        ("invite.decline", "decline"),
        ("request.gate", "request-gate"),
    ] {
        assert_eq!(
            providers(&manifest, capability),
            vec![service.to_owned()],
            "{capability}"
        );
    }
}

/// A part the stack keeps running only at the times its schedule names provides nothing
/// until it moves, so its fill stands unfilled: Recyclarr's quality sync is declared by
/// its installed copy's adapter alone.
#[test]
fn a_part_the_stack_runs_at_its_times_fills_nothing_until_it_moves() {
    let manifest = stack();
    let scheduled: Vec<String> = manifest
        .services
        .iter()
        .filter(|service| service.schedule.is_some())
        .map(|service| service.id.clone())
        .collect();
    assert_eq!(scheduled, ["recyclarr"]);
    assert_eq!(providers(&manifest, "quality.sync"), Vec::<String>::new());
}

/// Every service the household reaches by a hostname is a part the bundle installs, and
/// asks the proxy from its plugin, so no service the bundle assembles asks for it.
#[test]
fn every_service_given_a_household_hostname_asks_the_proxy() {
    assert_eq!(askers(&stack(), "proxy.front"), once(&[]));
    let mut named = 0;
    for pinned in lemonfiber_bundled::PINNED {
        let Ok(part) = lemonfiber_plugin::Manifest::from_toml(pinned.copy) else {
            continue;
        };
        for wiring in part
            .wirings
            .iter()
            .filter(|wiring| wiring.hostname.is_some())
        {
            named += 1;
            assert!(
                part.asking.iter().any(|ask| ask.capability == "proxy.front"
                    && (ask.service.is_none() || ask.service == wiring.service)),
                "{} names a hostname and does not ask the proxy",
                part.plugin.id
            );
        }
    }
    assert!(named > 0, "the bundle's parts name hostnames");
}

/// Every service whose panel the dashboard reads is a part the bundle installs, which asks
/// for it from its plugin, so no service the bundle assembles asks for one.
#[test]
fn no_service_the_bundle_assembles_asks_the_dashboard() {
    assert_eq!(askers(&stack(), "dashboard.show"), once(&[]));
}

/// The music server's plugin and the adapter in front of it.
const MUSIC: lemonfiber_testing::adapted::Adapted = lemonfiber_testing::adapted::Adapted {
    plugin: "navidrome",
    adapter: "navidrome-adapter",
    port: lemonfiber_testing::adapted::PORT,
};

/// The services of `moved` asking `capability`.
fn asking_from(moved: Option<lemonfiber_core::plugin::Installed>, capability: &str) -> Vec<String> {
    asked_from(moved, capability)
        .into_iter()
        .map(|(service, _)| service)
        .collect()
}

/// Each service of `moved` asking `capability`, with whether it asks each filler.
fn asked_from(
    moved: Option<lemonfiber_core::plugin::Installed>,
    capability: &str,
) -> Vec<(String, bool)> {
    moved
        .map(|installed| {
            installed
                .services
                .into_iter()
                .filter_map(|placed| {
                    let ask = placed
                        .asks
                        .iter()
                        .find(|ask| ask.capability == capability)?;
                    Some((placed.service.clone(), ask.each))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Each download client, the subtitle finder, the listening server, the music server, the
/// media server, the curators, the indexer aggregator and the request service, which the
/// bundle installs rather than assembles, asks the dashboard from its own plugin.
#[test]
fn each_installed_part_asks_the_dashboard_from_its_plugin() {
    for (moved, plugin) in [
        (
            lemonfiber_testing::curators::TELEVISION.installed(),
            lemonfiber_testing::curators::TELEVISION.plugin,
        ),
        (
            lemonfiber_testing::curators::FILM.installed(),
            lemonfiber_testing::curators::FILM.plugin,
        ),
        (
            lemonfiber_testing::curators::MUSIC.installed(),
            lemonfiber_testing::curators::MUSIC.plugin,
        ),
        (
            lemonfiber_testing::indexer::INDEXER.installed(),
            lemonfiber_testing::indexer::INDEXER.plugin,
        ),
        (
            lemonfiber_testing::requests::REQUESTS.installed(),
            lemonfiber_testing::requests::REQUESTS.plugin,
        ),
        (
            lemonfiber_testing::usenet::moved(),
            lemonfiber_testing::usenet::PLUGIN,
        ),
        (
            lemonfiber_testing::torrent::moved(),
            lemonfiber_testing::torrent::PLUGIN,
        ),
        (
            lemonfiber_testing::subtitles::moved(),
            lemonfiber_testing::subtitles::PLUGIN,
        ),
        (
            lemonfiber_testing::listening::MOVED.installed(),
            lemonfiber_testing::listening::PLUGIN,
        ),
        (
            lemonfiber_testing::media::moved(),
            lemonfiber_testing::media::PLUGIN,
        ),
        (MUSIC.installed(), MUSIC.plugin),
    ] {
        assert_eq!(
            asking_from(moved, "dashboard.show"),
            vec![plugin.to_owned()]
        );
    }
}

/// The listening server and the request service, which the bundle installs, are given
/// their household hostnames by their plugins, and so ask the proxy from there.
#[test]
fn the_installed_parts_given_a_household_hostname_ask_the_proxy_from_their_plugins() {
    for adapted in [
        lemonfiber_testing::listening::MOVED,
        lemonfiber_testing::requests::REQUESTS,
    ] {
        assert_eq!(
            asking_from(adapted.installed(), "proxy.front"),
            vec![adapted.plugin.to_owned()]
        );
    }
}

#[test]
fn the_request_service_asks_the_gate_and_the_gate_asks_what_it_admits_to() {
    assert_eq!(
        asking_from(
            lemonfiber_testing::requests::REQUESTS.installed(),
            "request.gate"
        ),
        vec![lemonfiber_testing::requests::REQUESTS.plugin.to_owned()]
    );
    let gate = lemonfiber_testing::guards::GATE;
    assert_eq!(
        asked_from(gate.installed(), "library.curate"),
        vec![(gate.plugin.to_owned(), true)]
    );
    assert_eq!(
        asked_from(gate.installed(), "identity.source"),
        vec![(gate.plugin.to_owned(), false)]
    );
}

#[test]
fn the_door_asks_the_media_server_and_names_none() {
    let manifest = stack();
    assert!(askers(&manifest, "media.serve").contains(&("door".to_owned(), false)));
    assert!(
        !manifest
            .wirings
            .iter()
            .any(|wiring| wiring.by == "door" && wiring.to.is_some()),
        "the door links to nothing by name"
    );
}

#[test]
fn the_decline_service_asks_what_it_acts_on() {
    let decline = lemonfiber_testing::guards::DECLINE;
    assert_eq!(
        asked_from(decline.installed(), "identity.source"),
        vec![(decline.plugin.to_owned(), false)]
    );
}

/// Every capability asked by a service of the stack or of a part the bundle pins.
fn asked_in_the_bundle() -> BTreeSet<String> {
    stack()
        .wirings
        .iter()
        .filter(|wiring| wiring.by != lemonfiber_manifest::ITSELF)
        .filter_map(|wiring| wiring.asks.clone())
        .chain(
            lemonfiber_testing::adapted::installed_parts()
                .into_iter()
                .flat_map(|installed| installed.services)
                .flat_map(|placed| placed.asks)
                .map(|ask| ask.capability),
        )
        .collect()
}

#[test]
fn nothing_in_the_bundle_asks_what_the_core_asks_of_one_filler() {
    use lemonfiber_core::filling::{ASKED_BY_THE_CORE, ASKED_OF_EACH_BY_THE_CORE};
    let asked = asked_in_the_bundle();
    for capability in ASKED_BY_THE_CORE {
        assert!(
            !asked.contains(capability) || ASKED_OF_EACH_BY_THE_CORE.contains(&capability),
            "{capability}"
        );
    }
}

/// Every capability the vocabulary names has a contract, and is asked: by something the
/// bundle carries, or by the core over that contract.
#[test]
fn every_capability_the_vocabulary_names_has_a_contract_and_is_asked() {
    let contracts: BTreeSet<&str> = lemonfiber_contract::capabilities::all()
        .iter()
        .map(|one| one.name)
        .collect();
    let asked = asked_in_the_bundle();
    let unasked: Vec<&str> = lemonfiber_plugin::vocabulary::carried()
        .iter()
        .map(|one| one.name)
        .filter(|name| {
            !contracts.contains(name)
                || !(asked.contains(*name)
                    || lemonfiber_core::filling::ASKED_BY_THE_CORE.contains(name))
        })
        .collect();

    assert!(unasked.is_empty(), "{unasked:?}");
}

/// Each capability a part of the bundle or the core asks one filler of, that a part the bundle
/// installs and one of another pinned plugin provide, has a choice of the stack's.
#[test]
fn what_two_pinned_parts_can_fill_and_one_is_asked_of_has_the_stacks_choice() {
    use lemonfiber_plugin::Manifest as Part;
    let parts: Vec<(bool, Part)> = lemonfiber_bundled::PINNED
        .iter()
        .map(|pinned| {
            let part = Part::from_toml(pinned.copy)
                .unwrap_or_else(|why| unreachable!("a pinned part does not read: {why}"));
            let installs = pinned.stage != Some(lemonfiber_bundled::Stage::Offered);
            (installs, part)
        })
        .collect();
    let mut asked: BTreeSet<String> = lemonfiber_core::filling::ASKED_BY_THE_CORE
        .into_iter()
        .filter(|capability| lemonfiber_contract::asked::of_one(capability))
        .map(str::to_owned)
        .collect();
    asked.extend(
        parts
            .iter()
            .filter(|(installs, _)| *installs)
            .flat_map(|(_, part)| &part.asking)
            .filter(|ask| !ask.each)
            .map(|ask| ask.capability.clone()),
    );
    let chosen: BTreeSet<String> = stack()
        .wirings
        .into_iter()
        .filter(|wiring| wiring.filled_by.is_some())
        .filter_map(|wiring| wiring.asks)
        .collect();

    let mut contested = 0;
    for capability in &asked {
        let filling: Vec<(bool, &str)> = parts
            .iter()
            .filter_map(|(installs, part)| {
                part.services
                    .iter()
                    .find(|service| service.provides.contains(capability))
                    .map(|service| (*installs, service.id.as_str()))
            })
            .collect();
        if filling.len() < 2 || !filling.iter().any(|(installs, _)| *installs) {
            continue;
        }
        contested += 1;
        assert!(chosen.contains(capability), "{capability}: {filling:?}");
    }
    assert!(contested > 0, "no two pinned parts fill one capability");
}
