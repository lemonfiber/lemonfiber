//! The containers of an egress the project no longer writes beside a service declaring
//! egress that it still places, which Compose cannot take away once its file stops
//! declaring them.

use std::collections::BTreeSet;

use crate::ports::docker::Container;
use crate::topology::Topology;

use super::super::super::Ctx;

/// What a container is judged against: the project, what it places, the services declaring
/// egress, and the services the operator's overlay declares.
pub(super) struct Beside<'a> {
    /// The Compose project.
    pub(super) project: &'a str,
    /// Where the project places each service.
    pub(super) topology: &'a Topology,
    /// Each service declaring egress.
    pub(super) declaring: &'a BTreeSet<String>,
    /// Each service the operator's overlay declares.
    pub(super) theirs: &'a [String],
}

impl Beside<'_> {
    /// Whether `service` names the egress of a service declaring egress that the project
    /// places, while neither the project nor the operator's overlay declares `service`.
    fn unwritten(&self, service: &str) -> bool {
        !self.topology.placed.contains_key(service)
            && !self.theirs.iter().any(|theirs| theirs == service)
            && service
                .strip_suffix(crate::egress::SUFFIX)
                .is_some_and(|beside| {
                    self.declaring.contains(beside) && self.topology.placed.contains_key(beside)
                })
    }
}

/// The engine's identifier of each of `containers` labelled with the project of `beside`
/// and with the service of an egress it no longer writes.
pub(super) fn stale(containers: &[Container], beside: &Beside<'_>) -> Vec<String> {
    containers
        .iter()
        .filter(|container| container.project == beside.project)
        .filter(|container| beside.unwritten(&container.service))
        .map(|container| container.id.clone())
        .collect()
}

/// Each service of the stack and of what is installed that declares egress; none from what
/// cannot be read.
fn declaring(ctx: &Ctx) -> BTreeSet<String> {
    let stacked = ctx
        .stack
        .manifest()
        .map(|manifest| {
            manifest
                .services
                .into_iter()
                .filter(|service| service.egress.is_some())
                .map(|service| service.id)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let installed = super::super::super::plugins::read(ctx)
        .map(|register| {
            register
                .installed()
                .iter()
                .flat_map(|one| &one.services)
                .filter(|placed| placed.fields.egress.is_some())
                .map(|placed| placed.service.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    stacked.into_iter().chain(installed).collect()
}

/// The engine's identifier of each container of an egress `topology` no longer places
/// beside a service declaring egress it places among `containers`, leaving each service
/// `theirs` names.
pub(super) fn of(
    ctx: &Ctx,
    containers: &[Container],
    topology: &Topology,
    theirs: &[String],
) -> Vec<String> {
    let declaring = declaring(ctx);
    stale(
        containers,
        &Beside {
            project: ctx.settings.project.as_str(),
            topology,
            declaring: &declaring,
            theirs,
        },
    )
}

#[cfg(test)]
mod tests;
