//! What a VPN guard's entry is written with so its network is closed from its first moment,
//! and opened again only by the last rules its own image runs.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::is_target;

use super::{literal, Unit};
use crate::fence::lasting::{source, Lifts, RESOLVING};
use crate::topology::Placed;

/// Where `unit`'s image reads its last rules, where it is a guard that names a file lemonfiber
/// can write there.
fn read_at<'u>(unit: &Unit<'u>) -> Option<&'u str> {
    unit.last_rules.filter(|path| is_target(path, true))
}

/// What `unit`, placed as `placed` says, is closed over from its first moment: what `shown`
/// holds for its image where it reads its last rules from a file and holds a network of its
/// own, and nothing otherwise.
pub(in crate::project) fn lifts(
    unit: &Unit<'_>,
    placed: &Placed,
    shown: &BTreeMap<String, Lifts>,
) -> Lifts {
    if read_at(unit).is_some() && matches!(placed, Placed::On(_)) {
        shown.get(&unit.image).copied().unwrap_or_default()
    } else {
        Lifts::default()
    }
}

/// Where the engine passes the names asked in the network of `unit`, placed as `placed` says, on
/// to: inside that network alone where it is a guard handed last rules, and wherever the engine
/// does otherwise.
pub(super) fn resolving(unit: &Unit<'_>, placed: &Placed) -> Vec<&'static str> {
    (read_at(unit).is_some() && matches!(placed, Placed::On(_)))
        .then_some(RESOLVING)
        .into_iter()
        .collect()
}

/// The mount of the last rules `unit` is handed, where it reads them from a file.
pub(super) fn mounted(
    unit: &Unit<'_>,
    placed: &Placed,
    shown: &BTreeMap<String, Lifts>,
) -> Option<String> {
    let at = read_at(unit)?;
    let file = lifts(unit, placed, shown).file();
    Some(format!("{}:{}:ro", source(&file), literal(at)))
}
