//! What the engine answers a fence needs: its containers holding the rules a fence
//! installs, its host's addresses, and a subnet of its own for each network of the project.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;

use crate::fence::Answered;
use crate::ports::program::{Ran, Run, Unran};
use crate::project::Project;
use crate::topology::Topology;

/// The fence image the stack pins.
pub(crate) const IMAGE: &str = "ghcr.io/lemonfiber/fence:0.19.0@sha256:9e1d000000000000000000000000000000000000000000000000000000000000";

/// The addresses the engine's host answers with.
pub(crate) const HOST: [IpAddr; 1] = [IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))];

/// An engine whose containers hold a fence's rules and whose host answers [`HOST`], every
/// other run answered with `rest`.
pub(crate) fn ready(rest: Result<Ran, Unran>) -> Arc<Proving> {
    Proving::commanded(
        vec![
            (
                crate::app::project::FENCE_PROBED,
                Proving::exited(0, crate::fence::HOLDS),
            ),
            (
                crate::app::project::FENCE_ASKED,
                Proving::exited(
                    0,
                    &HOST
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            ),
        ],
        rest,
    )
}

/// An engine answering what a fence needs as [`ready`] does, and no other run.
pub(crate) fn alone() -> Arc<Proving> {
    ready(Err(Unran::Unreachable {
        reason: "no engine in a test".to_owned(),
    }))
}

/// Each of `runs` but those asking the engine what a fence needs.
pub(crate) fn unfencing(runs: Vec<Run>) -> Vec<Run> {
    let fencing = [
        crate::app::project::FENCE_PROBED,
        crate::app::project::FENCE_ASKED,
    ];
    runs.into_iter()
        .filter(|run| {
            !run.args
                .first()
                .is_some_and(|first| fencing.contains(&first.as_str()))
        })
        .collect()
}

/// Each network `topology` declares, answered by the engine with the subnet the project
/// gives it, or else one of its own, routed through its first address.
pub(crate) fn answered(topology: &Topology) -> BTreeMap<String, Answered> {
    topology
        .networks
        .iter()
        .zip(0_u16..)
        .filter_map(|((name, network), slot)| {
            let [high, low] = slot.to_be_bytes();
            let (first, prefix) = network
                .subnet
                .unwrap_or((Ipv4Addr::new(10, high, low, 0), 24));
            let gateway = Ipv4Addr::from(u32::from(first).checked_add(1)?);
            let answered = Answered::of(
                &format!("{first}/{prefix}"),
                &gateway.to_string(),
                &format!("id-{name}"),
            )?;
            Some((name.clone(), answered))
        })
        .collect()
}

/// What `write` writes over the networks the engine answers for what it writes first.
pub(crate) fn settled(write: impl Fn(&BTreeMap<String, Answered>) -> Project) -> Project {
    write(&answered(&write(&BTreeMap::new()).topology))
}
