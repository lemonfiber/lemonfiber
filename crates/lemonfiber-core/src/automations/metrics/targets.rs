//! The scrape targets, derived from the definition of what is in the stack here: each service
//! settled with `metrics` is scraped where the service whose network it shares publishes its exporter's
//! port, and each one settled without it is unmonitored, save one an adapter in front of it
//! is scraped for.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::container::Metrics;

use crate::app::Ctx;
use crate::error::{Diagnose as _, Problem};
use crate::topology::Topology;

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
    /// What its dashboard is named after: the service it fronts where it fronts one, and
    /// itself where it fronts none or another target would be named the same.
    pub(super) drawn_as: String,
}

/// One service as the stack's definition declares it to the scraper.
#[derive(Debug, Clone, Copy)]
pub(super) struct Declared<'a> {
    /// The service, by its id.
    pub(super) service: &'a str,
    /// The exporter it declares, where it does.
    pub(super) metrics: Option<&'a Metrics>,
    /// The service it is the adapter of, where it fronts one.
    pub(super) fronts: Option<&'a str>,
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
    /// Each service declaring no exporter and fronted by none that does, by its id.
    pub(super) unmonitored: Vec<String>,
    /// Whether the engine could not say which containers there are, so one that belongs here
    /// may be left out.
    pub(super) unread: bool,
}

/// The targets of what is in the stack here.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(super) async fn of(ctx: &Ctx) -> Result<Targets, Box<Problem>> {
    let (watched, _) = crate::seed::run::read_watched(ctx)?;
    let here = crate::app::here::here(ctx, &watched).await?;
    let targets = placed(ctx, &here.narrowing(watched))?;
    Ok(Targets {
        unread: here.unread.is_some(),
        ..targets
    })
}

/// The targets of every service the stack declares and what is installed brings, in the
/// stack here or not.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(super) fn every(ctx: &Ctx) -> Result<Targets, Box<Problem>> {
    let (watched, _) = crate::seed::run::read_watched(ctx)?;
    placed(ctx, &watched)
}

/// The targets of `watched`, each where the stack's topology publishes it.
fn placed(ctx: &Ctx, watched: &crate::seed::run::Watched) -> Result<Targets, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|failure| Box::new(failure.problem()))?;
    let topology = crate::app::project::topology(ctx, &manifest)?;
    let declared = watched
        .services
        .iter()
        .map(|service| Declared {
            service: &service.id,
            metrics: service.metrics.as_ref(),
            fronts: None,
        })
        .chain(watched.installed.iter().flat_map(|plugin| {
            plugin.services.iter().map(|placed| Declared {
                service: &placed.service,
                metrics: placed.fields.metrics.as_ref(),
                fronts: placed.fronts.as_deref(),
            })
        }));
    Ok(derived(declared, &topology))
}

/// The targets of each service `declared`, placed on `topology`.
pub(super) fn derived<'a>(
    declared: impl Iterator<Item = Declared<'a>>,
    topology: &Topology,
) -> Targets {
    let mut targets = Targets::default();
    let mut fronted = BTreeMap::new();
    for Declared {
        service,
        metrics,
        fronts,
    } in declared
    {
        let Some(metrics) = metrics else {
            targets.unmonitored.push(service.to_owned());
            continue;
        };
        targets.scraped.push(Target {
            service: service.to_owned(),
            metrics: metrics.clone(),
            published_by: topology.namespace(service).unwrap_or(service).to_owned(),
            drawn_as: service.to_owned(),
        });
        if let Some(fronts) = fronts {
            fronted.insert(service.to_owned(), fronts.to_owned());
        }
    }
    targets
        .scraped
        .sort_by(|one, other| one.service.cmp(&other.service));
    targets
        .scraped
        .dedup_by(|one, other| one.service == other.service);
    let scraped: BTreeSet<String> = targets
        .scraped
        .iter()
        .map(|target| target.service.clone())
        .collect();
    for target in &mut targets.scraped {
        if let Some(service) = drawn_for(&target.service, &fronted, &scraped) {
            service.clone_into(&mut target.drawn_as);
        }
    }
    targets.unmonitored.sort();
    targets.unmonitored.dedup();
    targets.unmonitored.retain(|service| {
        !scraped.contains(service) && !fronted.values().any(|fronted| fronted == service)
    });
    targets
}

/// The service `adapter` is drawn for among `fronted`, the service each scraped adapter
/// fronts by the adapter's id: the one it fronts, where that one is not `scraped` itself and
/// no other scraped adapter fronts it.
fn drawn_for<'a>(
    adapter: &str,
    fronted: &'a BTreeMap<String, String>,
    scraped: &BTreeSet<String>,
) -> Option<&'a str> {
    let service = fronted.get(adapter)?;
    let alone = fronted.values().filter(|one| *one == service).count() == 1;
    (alone && !scraped.contains(service)).then_some(service.as_str())
}
