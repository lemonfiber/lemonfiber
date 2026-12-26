//! The networks the engine holds for the project that the project no longer declares, and
//! the containers of an egress it no longer writes.
//!
//! Compose never takes away a network its file stopped declaring, and one left holding a
//! subnet the project now fixes elsewhere stops the start that would create the new one.
//! So before a start, every network labelled with the project and declared neither by it
//! nor by the operator's overlay is disconnected from whatever is still on it and taken
//! away; a rehearsal names them and takes nothing. Compose cannot take away a container
//! whose service its file stopped declaring either, so before a start, and after a
//! teardown, every container labelled with the project and with the egress of a service
//! declaring egress the project places, which neither it nor the operator's overlay
//! declares, is taken away first; a rehearsal takes none.

mod egresses;

use crate::topology::Topology;

use super::super::Ctx;

/// The networks and the containers of egresses a start would take away.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sweep {
    /// Each network, by the engine's name.
    pub(crate) networks: Vec<String>,
    /// Each container of an egress the project no longer writes, by the engine's identifier.
    pub(crate) egresses: Vec<String>,
}

/// What the operator's overlay declares: its services and its networks, none where there
/// is none or it cannot be read.
async fn theirs(ctx: &Ctx) -> (Vec<String>, Vec<String>) {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return (Vec::new(), Vec::new());
    };
    ctx.seams
        .filesystem
        .read(&crate::overlay::at(env))
        .await
        .map(|text| {
            (
                crate::project::overlay::named(&text),
                crate::project::overlay::networks(&text),
            )
        })
        .unwrap_or_default()
}

/// The networks the engine holds for this project that neither `topology` nor the
/// operator's overlay declares, and each container of an egress `topology` no longer places
/// beside a service declaring egress it places. An engine that will not say holds none this
/// could name.
pub(crate) async fn swept(ctx: &Ctx, topology: &Topology) -> Sweep {
    let (services, networks) = theirs(ctx).await;
    let held = ctx
        .seams
        .networks
        .networks(&ctx.settings.project)
        .await
        .unwrap_or_default();
    Sweep {
        networks: held
            .into_iter()
            .filter(|network| {
                !topology.networks.contains_key(&network.declared)
                    && !networks.contains(&network.declared)
            })
            .map(|network| network.name)
            .collect(),
        egresses: egresses::of(ctx, topology, &services).await,
    }
}

/// Take away each container of an egress `topology` no longer places, once a teardown has
/// run, so nothing it left keeps the project's networks held.
pub(crate) async fn egresses_taken_down(ctx: &Ctx, topology: &Topology) {
    let (services, _) = theirs(ctx).await;
    egresses::taken_away(ctx, &egresses::of(ctx, topology, &services).await).await;
}

impl Sweep {
    /// Take every one of them away, the containers first, saying each that would not go
    /// and why.
    pub(crate) async fn taken_away(&self, ctx: &Ctx) {
        egresses::taken_away(ctx, &self.egresses).await;
        for network in &self.networks {
            if let Err(why) = ctx.seams.networks.removed(network).await {
                ctx.narrator
                    .say(&format!(
                        "a network the project no longer declares could not be taken away: \
                         {network}: {why}"
                    ))
                    .await;
            }
        }
    }
}
