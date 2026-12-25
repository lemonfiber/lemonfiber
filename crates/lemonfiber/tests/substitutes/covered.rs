//! Every capability the contract declares is proved by a substitute, or is one the
//! substitutes have always proved, or is exempt for a reason that still holds.

use std::collections::BTreeSet;

use super::{read, root, strings, Pinned, BUNDLED, NAMED, SERVES};

/// Why a capability is proved by no substitute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exempt {
    /// No second filler of it exists.
    NoSecondFiller,
    /// No maintained second filler of it exists.
    NoMaintainedSecondFiller,
    /// No plugin declares it in `provides`, so there is no filler to stand in for; this
    /// holds only while none the bundle pins or offers declares it.
    NoFiller,
    /// It is a facet no filler is chosen for, spoken instead by more than one plugin.
    Facet,
}

/// Each capability proved by no substitute, and why.
const EXEMPT: [(&str, Exempt); 9] = [
    ("archive.extract", Exempt::NoSecondFiller),
    ("torrent.crossseed", Exempt::NoSecondFiller),
    ("invite.decline", Exempt::NoSecondFiller),
    ("request.gate", Exempt::NoSecondFiller),
    ("stream.guard", Exempt::NoSecondFiller),
    ("release.announce", Exempt::NoMaintainedSecondFiller),
    ("metrics.render", Exempt::NoFiller),
    ("owner.claim", Exempt::Facet),
    ("indexer.pull", Exempt::Facet),
];

/// The contract's index of capabilities.
const INDEX: &str = "contract/capabilities/index.json";

/// Each capability the contract declares, with whether it is a facet.
fn declared() -> Vec<(String, bool)> {
    let path = root().join(INDEX);
    let Ok(written) = std::fs::read_to_string(&path) else {
        unreachable!("{} reads", path.display());
    };
    let Ok(index) = serde_json::from_str::<serde_json::Value>(&written) else {
        unreachable!("{} parses", path.display());
    };
    index
        .get("capabilities")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|one| {
            let capability = one.get("capability")?.as_str()?.to_owned();
            let facet = one
                .get("facet")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            Some((capability, facet))
        })
        .collect()
}

/// The capability each arm of `substitutes.toml` proves.
fn proved() -> BTreeSet<String> {
    let read: Result<Pinned, String> = read(&root().join("substitutes.toml"));
    let Ok(pinned) = read else {
        unreachable!("substitutes.toml reads: {read:?}");
    };
    pinned
        .substitute
        .into_iter()
        .map(|one| one.capability)
        .collect()
}

#[test]
fn every_capability_is_proved_by_an_arm_named_as_always_proved_or_exempt() {
    let declared = declared();
    let proved = proved();
    assert!(
        declared.len() > NAMED.len() + EXEMPT.len(),
        "the contract declares {} capabilities",
        declared.len()
    );
    assert!(proved.len() > NAMED.len(), "{} arms", proved.len());

    let unproved: Vec<&str> = declared
        .iter()
        .map(|(capability, _)| capability.as_str())
        .filter(|capability| {
            !proved.contains(*capability)
                && !NAMED.contains(capability)
                && !EXEMPT.iter().any(|(exempt, _)| exempt == capability)
        })
        .collect();
    assert_eq!(
        unproved,
        Vec::<&str>::new(),
        "proved by no substitute and exempt from none"
    );
}

#[test]
fn every_exemption_and_every_capability_always_proved_is_one_the_contract_declares() {
    let declared = declared();
    assert!(!declared.is_empty());
    let named = |capability: &str| declared.iter().any(|(one, _)| one == capability);

    for (capability, why) in EXEMPT {
        assert!(named(capability), "{capability} ({why:?}) is no capability");
        assert_eq!(
            declared
                .iter()
                .any(|(one, facet)| one == capability && *facet),
            why == Exempt::Facet,
            "{capability} ({why:?}) is exempt as a facet only where the contract makes it one"
        );
    }
    for capability in NAMED {
        assert!(named(capability), "{capability} is no capability");
    }
    let proved = proved();
    let exempt_and_proved: Vec<&str> = EXEMPT
        .iter()
        .map(|(capability, _)| *capability)
        .filter(|capability| proved.contains(*capability))
        .collect();
    assert_eq!(
        exempt_and_proved,
        Vec::<&str>::new(),
        "an exemption for what an arm proves is stale"
    );
}

#[test]
fn a_capability_exempt_for_want_of_a_filler_is_declared_by_no_plugin_the_bundle_carries() {
    let directory = root().join(BUNDLED);
    let Ok(entries) = std::fs::read_dir(&directory) else {
        unreachable!("{} lists", directory.display());
    };
    let manifests: Vec<toml::Value> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| std::fs::read_to_string(entry.path().join("plugin.toml")).ok())
        .filter_map(|written| toml::from_str(&written).ok())
        .collect();
    assert!(manifests.len() > 20, "{} plugins read", manifests.len());
    let provided: BTreeSet<&str> = manifests
        .iter()
        .flat_map(|manifest| {
            manifest
                .get("service")
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
        })
        .flat_map(|service| strings(service, "provides"))
        .collect();
    assert!(provided.contains(SERVES), "{provided:?}");

    let declared_after_all: Vec<&str> = EXEMPT
        .iter()
        .filter(|(_, why)| *why == Exempt::NoFiller)
        .map(|(capability, _)| *capability)
        .filter(|capability| provided.contains(capability))
        .collect();
    assert_eq!(
        declared_after_all,
        Vec::<&str>::new(),
        "exempt for want of a filler, yet a plugin the bundle carries provides it"
    );
}
