//! The profile each service is written under, and the siblings it waits on there.

use std::collections::BTreeMap;

use super::entry::Unit;
use super::{REPLACED, WAITING};

/// `unit`, written under [`WAITING`] where it is one of the services `waiting` holds back.
pub(super) fn waiting_for<'a>(mut unit: Unit<'a>, waiting: &[String]) -> Unit<'a> {
    if waiting.iter().any(|held| held == unit.id) {
        WAITING.clone_into(&mut unit.profile);
    }
    unit
}

/// Each of `units` waiting only on the siblings written in its own profile, so none waits
/// on a sibling the stack does not start beside it.
pub(super) fn started_together(units: &mut [Unit<'_>]) {
    let profiles: BTreeMap<String, String> = units
        .iter()
        .map(|unit| (unit.id.to_owned(), unit.profile.clone()))
        .collect();
    for unit in units {
        let profile = &unit.profile;
        unit.waits
            .retain(|sibling| profiles.get(sibling) == Some(profile));
    }
}

/// `unit`, written under [`REPLACED`] where it is one of the parts a choice of filler
/// `replaced`.
pub(super) fn replaced_by<'a>(mut unit: Unit<'a>, replaced: &[String]) -> Unit<'a> {
    if replaced.iter().any(|part| part == unit.id) {
        REPLACED.clone_into(&mut unit.profile);
    }
    unit
}
