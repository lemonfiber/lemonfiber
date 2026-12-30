//! What the seed hands a part beside the ones it stands on, read back from the part itself:
//! the cross-seed tool its torrent client and every indexer, and the announce watcher every
//! destination it delivers to.

use std::collections::BTreeSet;

use serde_json::Value;

use super::core::{Core, Ran};
use super::{declared, step};

/// The plugin that adds the same release from other trackers.
pub(super) const CROSS_SEED: &str = "cross-seed";

/// The states a connection the core holds is read back in once it holds it.
const HELD: [&str; 2] = ["wired", "already-wired"];

/// Hold every connection `ours` picks out of the report of the seed `seeded`, by its name, to
/// there being one and each being held.
///
/// # Panics
///
/// Where it names no such connection, or one is in any other state.
pub(super) fn held(seeded: &Ran, called: &str, ours: impl Fn(&str) -> bool) {
    let states: Vec<(&str, &str)> = listed(&seeded.said, "/data/wirings")
        .filter_map(|wiring| {
            let named = wiring.get("connection")?.as_str()?;
            let state = wiring.pointer("/state/state")?.as_str()?;
            ours(named).then_some((named, state))
        })
        .collect();
    assert!(
        !states.is_empty() && states.iter().all(|(_, state)| HELD.contains(state)),
        "{called} came to {states:?}:\n{}",
        seeded.printed
    );
}

/// Hold the cross-seed tool of `core` to holding the torrent client and the indexer
/// `indexer` after the seed `seeded`, each taking the credential it was handed.
///
/// # Panics
///
/// Where the seed reports either as anything else, or the tool reads back another.
pub(super) fn cross_seeding(core: &Core, seeded: &Ran, indexer: &str) {
    for ending in [" adding to ", " searching every indexer"] {
        held(seeded, ending, |named| {
            named.starts_with(CROSS_SEED) && named.contains(ending)
        });
    }
    let shown = core.run(&["cross-seed", "show"], "");
    step(&shown, "cross-seed show");
    assert_eq!(
        shown.said.pointer("/data/client/state"),
        Some(&Value::from("accepted")),
        "{}",
        shown.printed
    );
    assert_eq!(
        accepted(&shown.said, "/data/indexers"),
        BTreeSet::from([indexer.to_owned()]),
        "{}",
        shown.printed
    );
}

/// Hold the announce watcher of `core` to delivering to each of `services`, each a plugin's
/// own service of its id, every one taking the credential it was handed.
///
/// # Panics
///
/// Where it reads back another, naming both.
pub(super) fn delivering(core: &Core, services: &[&str]) {
    let shown = core.run(&["announce", "show"], "");
    step(&shown, "announce show");
    let named: BTreeSet<String> = services
        .iter()
        .filter_map(|one| Some(declared(one, one, "name")?.as_str()?.to_owned()))
        .collect();
    let delivers = accepted(&shown.said, "/data/destinations");
    assert!(
        named.len() == services.len() && named.is_subset(&delivers),
        "{named:?} not all among {delivers:?}:\n{}",
        shown.printed
    );
}

/// The name of each one `said` lists at `pointer` whose credential is taken.
fn accepted(said: &Value, pointer: &str) -> BTreeSet<String> {
    listed(said, pointer)
        .filter(|one| one.pointer("/credential/state") == Some(&Value::from("accepted")))
        .filter_map(|one| one.get("name")?.as_str().map(str::to_owned))
        .collect()
}

/// Each one `said` lists at `pointer`.
fn listed<'a>(said: &'a Value, pointer: &str) -> impl Iterator<Item = &'a Value> {
    said.pointer(pointer)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}
