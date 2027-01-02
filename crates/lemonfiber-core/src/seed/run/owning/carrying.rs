//! What an update that holds carries of who holds a part: the record that lemonfiber
//! holds it, moved to the new install where the part keeps where its state lives, the
//! siblings it is bound to and the adapter that claims it.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_manifest::container::{Fields, Mount, Rehearsal, UserMode, Value};

use super::recording::{ours, record_ours, unstamped};
use super::{Ctx, FIELD};
use crate::plugin::{Installed, Placed, Proving, Verdict};

/// What an adapter claiming a part keeps that reaches the part: what it is called, each
/// field of the `upstream.json` lemonfiber writes for it, where the part's whole
/// configuration directory lands in it, the rehearsal sibling it configures, and its
/// further mounts.
#[derive(PartialEq, Eq)]
struct Claimer<'a> {
    service: &'a str,
    upstream: &'a BTreeMap<String, String>,
    shares_config: Option<&'a str>,
    rehearsal: Option<&'a Rehearsal>,
    mount: Vec<(&'a str, &'a str, bool)>,
}

/// What of `mounts` is compared: where each comes from, where it goes and whether it is
/// read-only.
fn compared(mounts: &[Mount]) -> Vec<(&str, &str, bool)> {
    mounts
        .iter()
        .map(|mount| (mount.from.as_str(), mount.to.as_str(), mount.ro))
        .collect()
}

/// Each service of `installed` that answers `owner.claim` at its major for the part `id`.
fn claimers<'a>(installed: &'a Installed, id: &str) -> Vec<Claimer<'a>> {
    installed
        .services
        .iter()
        .filter(|placed| placed.answers(claim::CAPABILITY, claim::MAJOR))
        .filter(|placed| {
            installed
                .upstream_of(placed)
                .is_some_and(|part| part.service == id)
        })
        .map(|placed| Claimer {
            service: placed.service.as_str(),
            upstream: &placed.upstream,
            shares_config: placed.fields.shares_config.as_deref(),
            rehearsal: placed.fields.rehearsal.as_ref(),
            mount: compared(&placed.fields.mount),
        })
        .collect()
}

/// Where a service's state lives, what reads it and how it runs: compared on a part and
/// on each sibling it is bound to.
#[derive(PartialEq, Eq)]
struct Held<'a> {
    /// Its image's registry path, with no tag or digest.
    image: &'a str,
    /// Where its configuration directory is mounted, and whether read-only.
    config: (&'a str, bool),
    /// Whether the library is mounted, and whether read-only.
    data: (bool, bool),
    /// Its further mounts.
    mount: Vec<(&'a str, &'a str, bool)>,
    /// Its scratch paths in memory.
    tmpfs: &'a [String],
    /// Its environment as its manifest declares it.
    env: &'a BTreeMap<String, Value>,
    /// The arguments handed to its image's entrypoint.
    args: &'a [String],
    /// Who it runs as.
    user_mode: Option<&'a UserMode>,
}

/// What a part starts from and stands for, compared on the part only.
#[derive(PartialEq, Eq)]
struct Own<'a> {
    /// The digest of its starting files.
    starting: Option<&'a str>,
    /// The service of its plugin it fronts.
    fronts: Option<&'a str>,
    /// The stack's own service it moves in place of.
    replaces: Option<&'a str>,
}

/// Every field of one service, each compared or named as not.
struct Read<'a> {
    held: Held<'a>,
    own: Own<'a>,
    /// The siblings it shares its plugin's network with and the one it runs beside.
    bound: Vec<&'a str>,
}

/// What `placed` keeps.
///
/// Compared: its image's registry path, its configuration directory and the library and
/// whether each is read-only, each further mount, each scratch path, its environment, its
/// arguments, its starting files, who it runs as, what it fronts and what it moves in
/// place of; and the siblings it joins or runs beside, and theirs in turn, each by
/// [`Held`].
///
/// Not compared, so an update of any of them carries the record: its image's digest, tag
/// and base, how it is reached, published and listens, what it provides, speaks, asks and
/// is named, the `upstream.json` it is written (compared on its claimers), its health
/// check, posture, memory, network, egress, certificate, host name, schedule, metrics,
/// the paths it rebuilds, where it says its accounts are kept, where its page's pictures
/// are served from and its privileged shape. A shared configuration directory and a
/// rehearsal sibling are an adapter's, and are compared on the part's claimers.
fn read(placed: &Placed) -> Read<'_> {
    let Placed {
        service: _,
        image,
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
        offers: _,
        fronts,
        upstream: _,
        native: _,
        replaces,
        shape: _,
        asks: _,
        fields,
        reaches: _,
        asks_for: _,
        memory_mib: _,
        starting,
    } = placed;
    let Fields {
        publish: _,
        data_ro,
        config_ro,
        mount,
        shares_config: _,
        rehearsal: _,
        joins,
        with,
        accounts_in: _,
        accounts_at: _,
        pictures: _,
        rebuilt: _,
        tmpfs,
        env,
        user_mode,
        posture: _,
        mem_limit_mib: _,
        network: _,
        egress: _,
        certificate: _,
        container_hostname: _,
        args,
        checked: _,
        schedule: _,
        metrics: _,
    } = fields;
    Read {
        held: Held {
            image: image.as_str(),
            config: (config_path.as_str(), *config_ro),
            data: (*takes_data, *data_ro),
            mount: compared(mount),
            tmpfs: tmpfs.as_slice(),
            env,
            args: args.as_slice(),
            user_mode: user_mode.as_ref(),
        },
        own: Own {
            starting: starting.as_deref(),
            fronts: fronts.as_deref(),
            replaces: replaces.as_deref(),
        },
        bound: joins
            .iter()
            .map(String::as_str)
            .chain(with.as_deref())
            .collect(),
    }
}

/// What a part keeps, and each sibling it is bound to, directly or through another, by
/// name with what that one keeps.
#[derive(PartialEq, Eq)]
struct Kept<'a> {
    held: Held<'a>,
    own: Own<'a>,
    bound: Vec<(&'a str, Held<'a>)>,
}

/// The service `id` of `installed`.
fn placed<'a>(installed: &'a Installed, id: &str) -> Option<&'a Placed> {
    installed
        .services
        .iter()
        .find(|placed| placed.service == id)
}

/// Each sibling the service `id` of `installed` is bound to through `first`, directly or
/// through another, with what it holds; none where one of them is missing.
fn reached<'a>(
    installed: &'a Installed,
    id: &str,
    first: Vec<&'a str>,
) -> Option<BTreeMap<&'a str, Held<'a>>> {
    let mut reached: BTreeMap<&str, Held<'_>> = BTreeMap::new();
    let mut owed = first;
    while let Some(sibling) = owed.pop() {
        if sibling == id || reached.contains_key(sibling) {
            continue;
        }
        let Read { held, bound, .. } = read(placed(installed, sibling)?);
        reached.insert(sibling, held);
        owed.extend(bound);
    }
    Some(reached)
}

/// What the part `id` of `installed` keeps, where it brings the part and each sibling the
/// part is bound to, directly or through another.
fn kept<'a>(installed: &'a Installed, id: &str) -> Option<Kept<'a>> {
    let Read { held, own, bound } = read(placed(installed, id)?);
    let bound = reached(installed, id, bound)?;
    Some(Kept {
        held,
        own,
        bound: bound.into_iter().collect(),
    })
}

/// Each service of `installed` whose state the service `restored` may keep: that service,
/// each whose own `joins` or `with` reach it, directly or through another, and each bound
/// to a sibling its plugin does not bring.
pub(crate) fn resting_on<'a>(installed: &'a Installed, restored: &str) -> Vec<&'a str> {
    installed
        .services
        .iter()
        .filter(|placed| {
            placed.service == restored
                || reached(installed, &placed.service, read(placed).bound)
                    .is_none_or(|siblings| siblings.contains_key(restored))
        })
        .map(|placed| placed.service.as_str())
        .collect()
}

/// Whether the part `id` keeps what [`kept`] compares, and the adapters that claim it what
/// [`Claimer`] holds, from `was` to `would`.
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
