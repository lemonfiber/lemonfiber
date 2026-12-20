//! The scrape targets, derived from the stack's definition alone: each service settled with
//! `metrics` is scraped where the service whose network it shares publishes its exporter's
//! port, and each one settled without it is unmonitored.

use lemonfiber_manifest::container::Metrics;

use crate::app::Ctx;
use crate::error::{Diagnose as _, Problem};
use crate::topology::{Placed, Topology};

/// One service scraped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    /// The service, by its id.
    pub(super) service: String,
    /// The exporter it declares.
    pub(super) metrics: Metrics,
    /// The service whose entry publishes its exporter's port: its own, or that of the
    /// service whose network it runs inside.
    pub(super) published_by: String,
}

impl Target {
    /// Where its exporter answers inside the stack, as Prometheus names a target's instance.
    pub(super) fn instance(&self) -> String {
        format!("{}:{}", self.service, self.metrics.port)
    }
}

/// What the stack's definition makes of each of its services.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Targets {
    /// Each service scraped, by its id.
    pub(super) scraped: Vec<Target>,
    /// Each service declaring no exporter, by its id.
    pub(super) unmonitored: Vec<String>,
}

/// The targets of the stack this machine runs.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(super) fn of(ctx: &Ctx) -> Result<Targets, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|failure| Box::new(failure.problem()))?;
    let (
        crate::seed::run::Watched {
            services,
            installed,
            ..
        },
        _,
    ) = crate::seed::run::read_watched(ctx)?;
    let topology = crate::app::project::topology(ctx, &manifest)?;
    let declared = services
        .iter()
        .map(|service| (service.id.as_str(), service.metrics.as_ref()))
        .chain(installed.iter().flat_map(|plugin| {
            plugin
                .services
                .iter()
                .map(|placed| (placed.service.as_str(), placed.fields.metrics.as_ref()))
        }));
    Ok(derived(declared, &topology))
}

/// The targets of each service `declared`, with the exporter it declares where it does,
/// placed on `topology`.
pub(super) fn derived<'a>(
    declared: impl Iterator<Item = (&'a str, Option<&'a Metrics>)>,
    topology: &Topology,
) -> Targets {
    let mut targets = Targets::default();
    for (service, metrics) in declared {
        match metrics {
            Some(metrics) => targets.scraped.push(Target {
                service: service.to_owned(),
                metrics: metrics.clone(),
                published_by: match topology.placed.get(service) {
                    Some(Placed::Inside(host)) => host.clone(),
                    _ => service.to_owned(),
                },
            }),
            None => targets.unmonitored.push(service.to_owned()),
        }
    }
    targets
        .scraped
        .sort_by(|one, other| one.service.cmp(&other.service));
    targets
        .scraped
        .dedup_by(|one, other| one.service == other.service);
    targets.unmonitored.sort();
    targets.unmonitored.dedup();
    targets.unmonitored.retain(|service| {
        !targets
            .scraped
            .iter()
            .any(|target| &target.service == service)
    });
    targets
}
