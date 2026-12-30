//! Which services a project holds back under [`super::WAITING`].

use lemonfiber_manifest::Manifest;

use crate::model::Waiting;
use crate::plugin::Installed;
use crate::topology::Topology;

/// Every service a project holds back, by why.
pub(super) struct Held {
    /// Each a proof its plugin still owes was asked of and did not hold, and each held back
    /// with one.
    pub(super) owing: Vec<String>,
    /// Each that stays stopped until whoever left the household is kept out of the accounts a
    /// restore brought back, and each held back with one.
    pub(super) shut: Vec<String>,
    /// Each of those, and each waiting for a value only the operator gives.
    pub(super) waiting: Vec<String>,
    /// Each waiting for such a value, and each held back with one.
    pub(super) wanting: Vec<String>,
}

impl Held {
    /// Every service of `manifest`'s and `installed`'s held back, as `reading` and `topology`
    /// settle it.
    pub(super) fn of(
        manifest: &Manifest,
        installed: &[Installed],
        reading: &super::Reading<'_>,
        topology: &Topology,
    ) -> Self {
        let owing = owing(installed, topology);
        let shut = shut(reading.shut, installed, topology);
        let first: Vec<Waiting> = shut.iter().chain(&owing).cloned().collect();
        let named = |held: Vec<Waiting>| held.into_iter().map(|one| one.service).collect();
        Self {
            waiting: waiting(manifest, installed, reading, topology, &first),
            wanting: waiting(manifest, installed, reading, topology, &[]),
            owing: named(owing),
            shut: named(shut),
        }
    }
}

/// Each service of `installed` a proof its plugin still owes was asked of and did not hold,
/// and each held back with one, as `topology` and `installed` hold it: started only by the act
/// that asks that proof again, and kept from every other start until it holds.
fn owing(installed: &[Installed], topology: &Topology) -> Vec<Waiting> {
    crate::settings::waiting::through(
        installed
            .iter()
            .flat_map(Installed::failing)
            .map(|service| Waiting {
                service,
                wants: Vec::new(),
            })
            .collect(),
        topology,
        installed,
    )
}

/// Each of `shut`, which stay stopped until whoever left the household is kept out of the
/// accounts a restore brought back, and each held back with one, as `topology` and `installed`
/// hold it.
fn shut(shut: &[String], installed: &[Installed], topology: &Topology) -> Vec<Waiting> {
    crate::settings::waiting::through(
        shut.iter()
            .map(|one| Waiting::kept_shut(one, None))
            .collect(),
        topology,
        installed,
    )
}

/// Each service of `manifest`'s and `installed`'s held back, as `reading` and `topology`
/// settle it: each waiting for a value only the operator gives, each of `first`, held back for
/// another reason, and each held back with either.
fn waiting(
    manifest: &Manifest,
    installed: &[Installed],
    reading: &super::Reading<'_>,
    topology: &Topology,
    first: &[Waiting],
) -> Vec<String> {
    let valued =
        crate::settings::held_back(manifest, installed, reading.setting, reading.held, topology);
    crate::settings::waiting::through(
        first.iter().cloned().chain(valued).collect(),
        topology,
        installed,
    )
    .into_iter()
    .map(|held| held.service)
    .collect()
}
