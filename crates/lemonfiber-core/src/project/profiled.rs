//! The profile each service is written under, and the siblings it waits on there.

use std::collections::{BTreeMap, BTreeSet};

use super::entry::Unit;
use super::{Project, REPLACED, STOPPING, WAITING};

/// Each profile `unit` is written under: its own, or, where it is held back, the one it is
/// held under and the one a stop of its own activates.
pub(super) fn written(unit: &Unit<'_>) -> Vec<String> {
    unit.held.map_or_else(
        || vec![unit.profile.clone()],
        |held| vec![held.to_owned(), stopping(&unit.profile)],
    )
}

/// The profile a stop of `profile` activates to reach each service of it held back.
#[must_use]
pub fn stopping(profile: &str) -> String {
    format!("{STOPPING}{profile}")
}

impl Project {
    /// `profiles` and, for each of them the project holds a service back from, the one a
    /// stop activates to reach it.
    #[must_use]
    pub fn stopped_with(&self, profiles: &BTreeSet<String>) -> BTreeSet<String> {
        let written = super::document::profiles(&self.text);
        profiles
            .iter()
            .map(|profile| stopping(profile))
            .filter(|one| written.contains(one))
            .chain(profiles.iter().cloned())
            .collect()
    }

    /// Each service lemonfiber writes itself beside the stack's and the plugins': every
    /// fence, every egress and the pass service.
    #[must_use]
    pub fn beside(&self) -> Vec<String> {
        self.fences
            .values()
            .cloned()
            .chain(self.egresses_of(&self.routes_out.keys().cloned().collect::<Vec<_>>()))
            .chain(std::iter::once(crate::pass::SERVICE.to_owned()))
            .collect()
    }
}

/// `unit`, written under [`WAITING`] where it is one of the services `waiting` holds back.
pub(super) fn waiting_for<'a>(mut unit: Unit<'a>, waiting: &[String]) -> Unit<'a> {
    if waiting.iter().any(|held| held == unit.id) {
        unit.held = Some(WAITING);
    }
    unit
}

/// Each of `units` waiting only on the siblings written in its own profile, so none waits
/// on a sibling the stack does not start beside it.
pub(super) fn started_together(units: &mut [Unit<'_>]) {
    let profiles: BTreeMap<String, Vec<String>> = units
        .iter()
        .map(|unit| (unit.id.to_owned(), written(unit)))
        .collect();
    for unit in units {
        let under = written(unit);
        unit.waits
            .retain(|sibling| profiles.get(sibling) == Some(&under));
    }
}

/// `unit`, written under [`REPLACED`] where it is one of the parts a choice of filler
/// `replaced`.
pub(super) fn replaced_by<'a>(mut unit: Unit<'a>, replaced: &[String]) -> Unit<'a> {
    if replaced.iter().any(|part| part == unit.id) {
        unit.held = Some(REPLACED);
    }
    unit
}
