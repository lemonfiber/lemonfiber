//! What an update that holds carries of who holds a part: the record that lemonfiber
//! holds it, moved to the new install where the part keeps where its data lives and the
//! adapter that claims it.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_manifest::container::{Fields, Mount, Rehearsal, UserMode};

use super::recording::{ours, record_ours, unstamped};
use super::{Ctx, FIELD};
use crate::plugin::{Installed, Placed, Proving, Verdict};

/// Each service of `installed` that answers `owner.claim` at its major for the part `id`,
/// with each field of the `upstream.json` lemonfiber writes for it.
fn claimers<'a>(
    installed: &'a Installed,
    id: &str,
) -> Vec<(&'a str, &'a BTreeMap<String, String>)> {
    installed
        .services
        .iter()
        .filter(|placed| placed.answers(claim::CAPABILITY, claim::MAJOR))
        .filter(|placed| {
            installed
                .upstream_of(placed)
                .is_some_and(|part| part.service == id)
        })
        .map(|placed| (placed.service.as_str(), &placed.upstream))
        .collect()
}

/// Every field of a part that says where its state lives, whether it is kept, and what
/// may read or write it.
#[derive(PartialEq, Eq)]
struct Kept<'a> {
    /// Where its configuration directory is mounted, and whether read-only.
    config: (&'a str, bool),
    /// Whether the library is mounted, and whether read-only.
    data: (bool, bool),
    /// Its further mounts.
    mount: &'a [Mount],
    /// Where the configuration directory of the service it fronts lands in it.
    shares_config: Option<&'a str>,
    /// The sibling it configures as a rehearsal instance, and where that one's
    /// configuration directory lands in it.
    rehearsal: Option<&'a Rehearsal>,
    /// Its scratch paths in memory.
    tmpfs: &'a [String],
    /// Who it runs as.
    user_mode: Option<&'a UserMode>,
    /// The service of its plugin it fronts.
    fronts: Option<&'a str>,
    /// The stack's own service it moves in place of.
    replaces: Option<&'a str>,
}

/// What the part `id` of `installed` keeps, where it brings one.
///
/// Compared: the configuration directory and whether it is read-only, the library and
/// whether it is read-only, each further mount, a shared configuration directory, a
/// rehearsal sibling's, each scratch path, who it runs as, what it fronts and what it
/// moves in place of. Not compared, so an update of any of them carries the record: its
/// image, digest, tag and base, how it is reached, published and listens, what it
/// provides, speaks, asks and is named, its environment, arguments, health check,
/// posture, memory, network, egress, certificate, host name, schedule, metrics, the
/// siblings it joins or runs beside, the paths it rebuilds, its privileged shape, and its
/// starting files.
fn kept<'a>(installed: &'a Installed, id: &str) -> Option<Kept<'a>> {
    let placed = installed
        .services
        .iter()
        .find(|placed| placed.service == id)?;
    let Placed {
        service: _,
        image: _,
        digest: _,
        tag: _,
        built_on: _,
        config_path,
        takes_data,
        reached: _,
        provides: _,
        name: _,
        description: _,
        icon: _,
        health: _,
        hidden: _,
        listens: _,
        contract: _,
        media_types: _,
        networks: _,
        speaks: _,
        fronts,
        upstream: _,
        native: _,
        replaces,
        shape: _,
        asks: _,
        fields,
        reaches: _,
        asks_for: _,
        starting: _,
    } = placed;
    let Fields {
        publish: _,
        data_ro,
        config_ro,
        mount,
        shares_config,
        rehearsal,
        joins: _,
        with: _,
        rebuilt: _,
        tmpfs,
        env: _,
        user_mode,
        posture: _,
        mem_limit_mib: _,
        network: _,
        egress: _,
        certificate: _,
        container_hostname: _,
        args: _,
        checked: _,
        schedule: _,
        metrics: _,
    } = fields;
    Some(Kept {
        config: (config_path.as_str(), *config_ro),
        data: (*takes_data, *data_ro),
        mount: mount.as_slice(),
        shares_config: shares_config.as_deref(),
        rehearsal: rehearsal.as_ref(),
        tmpfs: tmpfs.as_slice(),
        user_mode: user_mode.as_ref(),
        fronts: fronts.as_deref(),
        replaces: replaces.as_deref(),
    })
}

/// Whether the part `id` keeps what [`kept`] compares, and the adapters that claim it and
/// what they point at, from `was` to `would`.
pub(super) fn unchanged(was: &Installed, would: &Installed, id: &str) -> bool {
    kept(was, id).is_some_and(|before| kept(would, id) == Some(before))
        && claimers(was, id) == claimers(would, id)
}

/// Each part of `would` whose claim one of `proofs`, asked by its update, read open.
pub(crate) fn read_open(would: &Installed, proofs: &[Proving]) -> Vec<String> {
    proofs
        .iter()
        .filter(|proving| matches!(proving.came_to, Some(Verdict::Open { .. })))
        .filter_map(|proving| {
            let asked = proving.of.as_deref()?;
            let placed = would.services.iter().find(|one| one.service == asked)?;
            would.upstream_of(placed).map(|part| part.service.clone())
        })
        .collect()
}

/// Record, in the baseline, what an update that holds from `was` to `would` carries of
/// who holds each service of either, where it is not a rehearsal and the baseline reads:
/// one recorded lemonfiber's under `was`'s install, or under none, is recorded so under
/// `would`'s where `would` brings it [`unchanged`] and its update did not read it open, as
/// each of `opened` was; any other recorded so under none is forgotten.
pub(crate) fn carried(ctx: &Ctx, (was, would): (&Installed, &Installed), opened: &[String]) {
    if ctx.dry_run {
        return;
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let mut services: Vec<&str> = [was, would]
        .iter()
        .flat_map(|installed| {
            installed
                .services
                .iter()
                .map(|placed| placed.service.as_str())
        })
        .filter(|id| ours(&baseline, id, was.installed_at))
        .collect();
    services.sort_unstable();
    services.dedup();
    if lost || services.is_empty() {
        return;
    }
    let at = ctx.stamp();
    for id in services {
        if unchanged(was, would, id) && !opened.iter().any(|one| one == id) {
            record_ours(&mut baseline, (id, would.installed_at), at);
        } else if unstamped(&baseline, id) {
            baseline.forget(id, FIELD);
        }
    }
    super::super::save_baseline(ctx, &baseline);
}

#[cfg(test)]
mod tests;
