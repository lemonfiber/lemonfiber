//! The containers of a service the project no longer declares, which the engine goes on
//! running: the pass service's own, which a start takes away since lemonfiber writes that
//! service itself and it keeps no data, and any other, which is only named.

use super::super::super::Ctx;
use crate::model::LeftOver;
use crate::ports::docker::{Container, Lifecycle, Network};
use crate::topology::{block, Block, Topology};

/// How much of a container's identifier the engine is asked for it by.
const NAMED_BY: usize = 12;

/// Each of `containers` of the project whose service `topology` places neither itself nor
/// beside a service it places, and `theirs` does not name, but for one of a command run
/// once.
pub(super) fn of<'a>(
    ctx: &Ctx,
    containers: &'a [Container],
    topology: &Topology,
    theirs: &[String],
) -> Vec<&'a Container> {
    let placed = |service: &str| topology.placed.contains_key(service);
    containers
        .iter()
        .filter(|container| {
            let service = container.service.as_str();
            container.project == ctx.settings.project
                && !container.one_off
                && !placed(service)
                && !theirs.iter().any(|named| named == service)
                && ![crate::egress::SUFFIX, crate::fence::SUFFIX]
                    .iter()
                    .any(|suffix| service.strip_suffix(suffix).is_some_and(placed))
        })
        .collect()
}

/// Whether `container` was the pass service of lemonfiber's own, running an image of
/// `published`, those on this machine in the repository lemonfiber is published to.
pub(super) fn passes(
    container: &Container,
    published: &std::collections::BTreeSet<String>,
) -> bool {
    container.service == crate::pass::SERVICE && published.contains(&container.image_id)
}

/// Whether `network` stands under one of `containers` that runs, while no network of
/// `topology` needs its addresses.
pub(super) fn stood_on(network: &Network, containers: &[&Container], topology: &Topology) -> bool {
    containers.iter().any(|one| runs_on(one, &network.name)) && !needed(network, topology)
}

/// Whether `container` is up, or being brought up again, on the network named `network`.
fn runs_on(container: &Container, network: &str) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Running | Lifecycle::Paused | Lifecycle::Restarting
    ) && container.networks.iter().any(|on| on == network)
}

/// Whether a network of `topology` holds an address of `network`.
fn needed(network: &Network, topology: &Topology) -> bool {
    network
        .shape
        .subnet
        .as_deref()
        .and_then(block)
        .is_some_and(|held| {
            topology
                .networks
                .values()
                .filter_map(|declared| declared.subnet)
                .any(|declared| meeting(held, declared))
        })
}

/// Whether `one` and `other` hold an address in common.
fn meeting(one: Block, other: Block) -> bool {
    let apart = 32_u32.saturating_sub(u32::from(one.1.min(other.1)));
    let first = |of: Block| u64::from(u32::from(of.0)) >> apart;
    first(one) == first(other)
}

/// `container` as a start names it, cut off where one of `taken` stood under it.
pub(super) fn named(ctx: &Ctx, container: &Container, taken: &[String]) -> LeftOver {
    let mut command = ctx.settings.docker.command();
    command.extend([
        "rm".to_owned(),
        "--force".to_owned(),
        container.id.chars().take(NAMED_BY).collect(),
    ]);
    LeftOver {
        service: container.service.clone(),
        remove: crate::shell::line(&command, crate::platform::HOST_OS),
        cut_off: taken.iter().any(|network| runs_on(container, network)),
    }
}

#[cfg(test)]
mod tests;
