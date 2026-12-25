//! The networks the engine holds for the project that the project no longer declares.
//!
//! Compose never takes away a network its file stopped declaring, and one left holding a
//! subnet the project now fixes elsewhere stops the start that would create the new one.
//! So before a start, every network labelled with the project and declared neither by it
//! nor by the operator's overlay is disconnected from whatever is still on it and taken
//! away; a rehearsal names them and takes nothing. So is every container of an egress the
//! project no longer writes beside a service it still runs, which Compose cannot take away
//! once its file stops declaring it.

use crate::topology::Topology;

use super::super::Ctx;

/// The networks a start would take away, by the engine's names for them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sweep {
    /// Each one, by the engine's name.
    pub(crate) networks: Vec<String>,
    /// Each container of an egress the project no longer writes, by the engine's identifier.
    pub(crate) egresses: Vec<String>,
}

/// The networks the engine holds for this project that neither `topology` nor the
/// operator's overlay declares, and each container labelled with this project and with the
/// service of an egress `topology` no longer places beside a service it places, by the
/// engine's identifier. An engine that will not say holds none this could name.
pub(crate) async fn swept(ctx: &Ctx, topology: &Topology) -> Sweep {
    let project = ctx.settings.project.as_str();
    let egresses = ctx
        .seams
        .engine
        .list(project)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|container| container.project == project && unwritten(topology, &container.service))
        .map(|container| container.id)
        .collect();
    let held = ctx
        .seams
        .networks
        .networks(&ctx.settings.project)
        .await
        .unwrap_or_default();
    let theirs = match ctx.settings.env_file.as_deref() {
        Some(env) => ctx
            .seams
            .filesystem
            .read(&crate::overlay::at(env))
            .await
            .map(|text| crate::project::overlay::networks(&text))
            .unwrap_or_default(),
        None => Vec::new(),
    };
    Sweep {
        networks: held
            .into_iter()
            .filter(|network| {
                !topology.networks.contains_key(&network.declared)
                    && !theirs.contains(&network.declared)
            })
            .map(|network| network.name)
            .collect(),
        egresses,
    }
}

/// Whether `service` names the egress of a service `topology` places, and `topology` places
/// no service by that name.
fn unwritten(topology: &Topology, service: &str) -> bool {
    service
        .strip_suffix(crate::egress::SUFFIX)
        .is_some_and(|beside| topology.placed.contains_key(beside))
        && !topology.placed.contains_key(service)
}

impl Sweep {
    /// Take every one of them away, the containers first, saying each that would not go
    /// and why.
    pub(crate) async fn taken_away(&self, ctx: &Ctx) {
        for container in &self.egresses {
            let mut command = vec!["docker".to_owned()];
            if let Some(endpoint) = ctx.settings.docker.endpoint() {
                command.extend(["--host".to_owned(), endpoint.to_owned()]);
            }
            command.extend(["rm".to_owned(), "--force".to_owned(), container.clone()]);
            let why = match ctx.seams.runner.run(&command).await {
                Ok(output) if output.succeeded() => continue,
                Ok(refused) => refused.stderr.trim().to_owned(),
                Err(failure) => failure.to_string(),
            };
            ctx.narrator
                .say(&format!(
                    "an egress the project no longer writes could not be taken away: \
                     {container}: {why}"
                ))
                .await;
        }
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
