//! Every plugin the bundle pins, held to asking for each thing lemonfiber hands the contract
//! it speaks.

use lemonfiber_bundled::{Pinned, PINNED};
use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::indexer::search;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::request::{gate, intake};
use lemonfiber_contract::capabilities::stream::guard;

use super::super::{pairings, CONTRACTED, CURATES, SEARCHES, SOLVES, TORRENT};
use super::shipped;
use crate::plugin::{Asking, Installed, Placed};
use crate::test_support::adapted::Adapted;
use crate::wiring::Chosen;

/// What a service is reached with by its own ask outside [`CONTRACTED`]: the identity source
/// the request service signs its people in against and the request gate judges by, and the
/// library the stream guard stands in front of.
const BESIDE: [(&str, &str, u32); 3] = [
    (source::CAPABILITY, intake::CAPABILITY, intake::MAJOR),
    (source::CAPABILITY, gate::CAPABILITY, gate::MAJOR),
    (serve::CAPABILITY, guard::CAPABILITY, guard::MAJOR),
];

/// The operation that hands an indexer what it asked `capability` for, which an adapter may
/// answer that its upstream has no place for.
fn handing(capability: &str) -> Option<&'static str> {
    match capability {
        CURATES => Some("register_application"),
        SOLVES => Some("add_proxy"),
        _ => None,
    }
}

/// Whether `pinned` was recorded answering `operation` of `contract` as unsupported.
fn declines(pinned: &Pinned, (contract, major): (&str, u32), operation: &str) -> bool {
    let recorded = format!("conformance/{contract}@{major}/{operation}-answers.json");
    pinned
        .files
        .iter()
        .find(|(path, _)| *path == recorded)
        .and_then(|(_, text)| serde_json::from_slice::<serde_json::Value>(text).ok())
        .is_some_and(|answer| {
            answer.pointer("/response/json/type") == Some(&serde_json::json!("unsupported"))
        })
}

/// Whether `placed`, or the service of `installed` it stands in front of, asks for
/// `capability`.
fn asks(installed: &Installed, placed: &Placed, capability: &str) -> bool {
    installed
        .services
        .iter()
        .filter(|one| one.service == placed.service || Some(&one.service) == placed.fronts.as_ref())
        .flat_map(Placed::asking)
        .any(|ask| ask.capability == capability)
}

/// Each thing `pinned` is handed over a contract it speaks and does not ask for.
fn unasked(pinned: &Pinned) -> Vec<String> {
    let plugin = pinned.first_party.plugin;
    let installed = Adapted {
        plugin,
        adapter: plugin,
        port: 0,
    }
    .installed();
    let Some(installed) = installed else {
        return vec![format!("{plugin} does not read")];
    };
    let mut found = Vec::new();
    for placed in &installed.services {
        for (capability, contract, major) in CONTRACTED.iter().chain(&BESIDE) {
            let spoken = lemonfiber_contract::speaks(&placed.speaks, contract, *major);
            let declined = *contract == search::CAPABILITY
                && handing(capability)
                    .is_some_and(|operation| declines(pinned, (contract, *major), operation));
            if spoken && !declined && !asks(&installed, placed, capability) {
                found.push(format!(
                    "{plugin} speaks {contract} and does not ask for {capability}"
                ));
            }
        }
    }
    found
}

/// lemonfiber hands a service what its plugin asks for and nothing else, so a plugin that
/// does not ask is handed nothing, and no pass has anything to report about it.
#[test]
fn every_bundled_plugin_asks_for_each_thing_the_contract_it_speaks_is_handed() {
    let missing: Vec<String> = PINNED.iter().flat_map(unasked).collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

/// The bundle pins a speaker of every contract something is handed over, so the rule above
/// judges each of them.
#[test]
fn every_contract_something_is_handed_over_is_spoken_by_a_bundled_plugin() {
    let unspoken: Vec<&str> = CONTRACTED
        .iter()
        .chain(&BESIDE)
        .filter(|(_, contract, major)| {
            !PINNED.iter().any(|pinned| {
                let read = lemonfiber_plugin::Manifest::from_toml(pinned.copy);
                read.is_ok_and(|manifest| {
                    Installed::of(&manifest)
                        .services
                        .iter()
                        .any(|one| lemonfiber_contract::speaks(&one.speaks, contract, *major))
                })
            })
        })
        .map(|(_, contract, _)| *contract)
        .collect();
    assert_eq!(unspoken, Vec::<&str>::new());
}

/// The cross-seed tool's adapter asks for what the tool asks for, since it looks at the
/// credentials the tool was handed: the tool is told about each once.
#[test]
fn an_adapter_asking_beside_its_upstream_leaves_the_upstream_told_once() {
    let tool = Adapted {
        plugin: "cross-seed",
        adapter: "cross-seed-adapter",
        port: 0,
    };
    let mut installed = tool.installed().into_iter().collect::<Vec<_>>();
    let asks = [TORRENT, SEARCHES].map(|capability| Asking {
        native: None,
        capability: capability.to_owned(),
        each: false,
        files: None,
        media_types: Vec::new(),
    });
    for placed in installed.iter_mut().flat_map(|one| &mut one.services) {
        if [tool.plugin, tool.adapter].contains(&placed.service.as_str()) {
            placed.asks = asks.to_vec();
        }
    }

    let fillers = shipped(&installed, &Chosen::default(), |_| ());

    assert_eq!(
        fillers
            .asks()
            .iter()
            .filter(|ask| ask.by == tool.adapter)
            .count(),
        2,
        "the adapter's asks are settled, so it reaches what fills them"
    );
    let pairings = pairings(&fillers);
    let told: Vec<(&str, &str)> = pairings
        .iter()
        .filter(|pairing| pairing.asker.id.starts_with(tool.plugin))
        .map(|pairing| (pairing.asker.id.as_str(), pairing.ask.capability.as_str()))
        .collect();
    let mut capabilities: Vec<&str> = told.iter().map(|(_, capability)| *capability).collect();
    capabilities.dedup();
    assert!(
        told.iter().all(|(asker, _)| *asker == tool.plugin),
        "{told:?}"
    );
    assert_eq!(capabilities, [TORRENT, SEARCHES], "{told:?}");
}
