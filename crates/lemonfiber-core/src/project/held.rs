//! Which services a project holds back under [`super::WAITING`].

use lemonfiber_manifest::Manifest;

use crate::model::Waiting;
use crate::plugin::Installed;
use crate::topology::Topology;

/// Each service of `installed` a proof its plugin still owes is asked of, and each held
/// back with one, as `topology` and `installed` hold it: started only by the act that asks
/// that proof, and kept from every other start until it holds.
pub(super) fn owing(installed: &[Installed], topology: &Topology) -> Vec<Waiting> {
    crate::settings::waiting::through(
        installed
            .iter()
            .flat_map(Installed::owing)
            .map(|service| Waiting {
                service,
                wants: Vec::new(),
            })
            .collect(),
        topology,
        installed,
    )
}

/// Each of the stack's own services among `manifest`'s that no part of `installed` runs in the
/// place of, while an install of one of its id was begun and is not done, as `reading` says.
pub(super) fn unfinished(
    manifest: &Manifest,
    installed: &[Installed],
    reading: &super::Reading<'_>,
) -> Vec<String> {
    super::written(manifest, installed)
        .map(|service| &service.id)
        .filter(|id| reading.unfinished.contains(*id))
        .cloned()
        .collect()
}

/// Each service of `manifest`'s and `installed`'s held back, as `reading` and `topology`
/// settle it: each waiting for a value only the operator gives, each of `owing` and of
/// `unfinished`, and each held back with one of those.
pub(super) fn waiting(
    manifest: &Manifest,
    installed: &[Installed],
    reading: &super::Reading<'_>,
    topology: &Topology,
    (owing, unfinished): (&[Waiting], &[String]),
) -> Vec<String> {
    let begun = unfinished.iter().map(|service| Waiting {
        service: service.clone(),
        wants: Vec::new(),
    });
    let valued =
        crate::settings::held_back(manifest, installed, reading.setting, reading.held, topology);
    crate::settings::waiting::through(
        valued
            .into_iter()
            .chain(owing.iter().cloned())
            .chain(begun)
            .collect(),
        topology,
        installed,
    )
    .into_iter()
    .map(|held| held.service)
    .collect()
}
