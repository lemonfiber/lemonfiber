//! What the seed hands a part beside the ones it stands on, read back from the part itself:
//! the cross-seed tool its torrent client and every indexer, and the announce watcher every
//! destination it delivers to.

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::Value;

use super::core::{Core, Ran};
use super::{declared, step, waited};

/// The plugin that adds the same release from other trackers.
pub(super) const CROSS_SEED: &str = "cross-seed";

/// The states a connection the core holds is read back in once it holds it.
pub(super) const HELD: &[&str] = &["wired", "already-wired"];

/// The states a connection is read back in once a part that takes it up as it starts was
/// handed it: held already, or started again for it.
const TAKEN_UP: &[&str] = &["wired", "already-wired", "restarted"];

/// The state a connection is read back in by a seed that hands nothing over and starts nothing
/// again.
const SETTLED: &[&str] = &["already-wired"];

/// How long a part started again may take to answer with what it was handed.
const UP_WITHIN: Duration = Duration::from_secs(60);

/// Hold every connection `ours` picks out of the report of the seed `seeded`, by its name, to
/// there being one and each being in one of `held_as`.
///
/// # Panics
///
/// Where it names no such connection, or one is in any other state.
pub(super) fn held(seeded: &Ran, called: &str, held_as: &[&str], ours: impl Fn(&str) -> bool) {
    let states: Vec<(&str, &str)> = listed(&seeded.said, "/data/wirings")
        .filter_map(|wiring| {
            let named = wiring.get("connection")?.as_str()?;
            let state = wiring.pointer("/state/state")?.as_str()?;
            ours(named).then_some((named, state))
        })
        .collect();
    assert!(
        !states.is_empty() && states.iter().all(|(_, state)| held_as.contains(state)),
        "{called} came to {states:?}:\n{}",
        seeded.printed
    );
}

/// Hold the cross-seed tool of `core` to holding the torrent client and every indexer,
/// `indexer` among them, after the seed `seeded`, each taking the credential it was handed, and to a seed
/// after that starting nothing again.
///
/// # Panics
///
/// Where the seed reports either as anything else, or the tool reads back another.
pub(super) fn cross_seeding(core: &Core, seeded: &Ran, indexer: &str) {
    let came = |seeded: &Ran, held_as: &[&str]| {
        for ending in [" adding to ", " searching every indexer"] {
            held(seeded, ending, held_as, |named| {
                named.starts_with(CROSS_SEED) && named.contains(ending)
            });
        }
    };
    came(seeded, TAKEN_UP);
    let mut read = String::new();
    let holds = waited(UP_WITHIN, || {
        let shown = core.run(&["cross-seed", "show"], "");
        read = shown.printed;
        let client = super::serving::documents(&shown.said)
            .into_iter()
            .find_map(|one| one.pointer("/data/client/state"));
        let taken = accepted(&shown.said, "/data/indexers");
        client == Some(&Value::from("accepted"))
            && taken.contains(indexer)
            && taken.len() == listed(&shown.said, "/data/indexers").count()
    });
    assert!(
        holds,
        "cross-seed does not hold its torrent client and every indexer, {indexer} among them:\n{read}"
    );
    let again = core.run(&["seed"], "");
    step(&again, "a seed once cross-seed holds what it was handed");
    came(&again, SETTLED);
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

/// Each one any document of `said` lists at `pointer`.
fn listed<'a>(said: &'a Value, pointer: &'a str) -> impl Iterator<Item = &'a Value> {
    super::serving::documents(said)
        .into_iter()
        .filter_map(move |one| one.pointer(pointer)?.as_array())
        .flatten()
}
