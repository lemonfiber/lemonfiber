//! Which services a project holds back under [`super::WAITING`].

use lemonfiber_manifest::Manifest;

use crate::model::Waiting;
use crate::plugin::Installed;
use crate::topology::Topology;

/// Each service of `installed` a proof its plugin still owes is asked of, and each held
/// back with one, as `topology` and `installed` hold it: started only by the act that asks
/// that proof, and kept from every other start until it holds; `unset`, a service that owes
/// being set up, among them.
pub(super) fn owing(
    installed: &[Installed],
    topology: &Topology,
    unset: Option<&str>,
) -> Vec<Waiting> {
    crate::settings::waiting::through(
        installed
            .iter()
            .flat_map(Installed::owing)
            .chain(unset.map(str::to_owned))
            .map(|service| Waiting {
                service,
                wants: Vec::new(),
            })
            .collect(),
        topology,
        installed,
    )
}

/// Each service of `manifest`'s and `installed`'s held back, as `reading` and `topology`
/// settle it: each waiting for a value only the operator gives, each of `owing`, and each
/// held back with either.
pub(super) fn waiting(
    manifest: &Manifest,
    installed: &[Installed],
    reading: &super::Reading<'_>,
    topology: &Topology,
    owing: &[Waiting],
) -> Vec<String> {
    let valued =
        crate::settings::held_back(manifest, installed, reading.setting, reading.held, topology);
    crate::settings::waiting::through(
        valued.into_iter().chain(owing.iter().cloned()).collect(),
        topology,
        installed,
    )
    .into_iter()
    .map(|held| held.service)
    .collect()
}
