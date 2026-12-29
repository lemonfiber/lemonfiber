//! The networks the project ends on once every part a start installs is installed: made
//! before the first of them, and handed to each fence from its first start, so no install
//! after it creates a fence again.

use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_manifest::Manifest;

use super::super::Ctx;
use super::placed_on;
use crate::plugin::Installed;
use crate::topology::{Block, Network, Topology};

impl Ctx {
    /// The same context, installing `parts`.
    #[must_use]
    pub(crate) fn expecting(mut self, parts: Vec<Installed>) -> Self {
        self.coming = Arc::new(parts);
        self
    }

    /// The same context, a plugin installed or updated in it being one part of a larger act.
    #[must_use]
    pub(crate) fn in_parts(mut self) -> Self {
        self.parted = true;
        self
    }

    /// Whether this run still installs parts, one after the other.
    #[must_use]
    pub(crate) fn installs_more(&self) -> bool {
        !self.coming.is_empty()
    }
}

/// Where the project places every service and network once each part `ctx` installs is
/// recorded beside `installed`; nothing where it installs none.
pub(crate) fn coming(ctx: &Ctx, manifest: &Manifest, installed: &[Installed]) -> Option<Topology> {
    if ctx.coming.is_empty() {
        return None;
    }
    let every: Vec<Installed> = installed
        .iter()
        .filter(|one| !ctx.coming.iter().any(|part| part.plugin == one.plugin))
        .chain(ctx.coming.iter())
        .cloned()
        .collect();
    let settled = ctx.clone().expecting(Vec::new());
    Some(placed_on(&settled, manifest, &every))
}

/// `topology` with every network the project ends on once each part `ctx` installs is
/// recorded, but one whose fixed subnet a network of `topology` holds until then: as it is
/// where it installs none, or where the stack or the register cannot be read.
pub(super) fn awaited(ctx: &Ctx, topology: &Topology) -> Topology {
    let mut every = topology.clone();
    let ends = ctx
        .stack
        .manifest()
        .ok()
        .zip(super::super::plugins::read(ctx).ok())
        .and_then(|(manifest, register)| coming(ctx, &manifest, register.installed()));
    let held: BTreeSet<Block> = topology
        .networks
        .values()
        .filter_map(|network| network.fixed)
        .map(|fixed| fixed.whole)
        .collect();
    let free = |network: &Network| {
        network
            .fixed
            .is_none_or(|fixed| !held.contains(&fixed.whole))
    };
    for (name, network) in ends.into_iter().flat_map(|ends| ends.networks) {
        if free(&network) {
            every.networks.entry(name).or_insert(network);
        }
    }
    every
}
