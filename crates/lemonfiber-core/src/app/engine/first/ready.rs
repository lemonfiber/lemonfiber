//! Each part a first start started claimed as soon as it and the adapter in front of it
//! are ready, not once everything the start started is.

use std::collections::{BTreeMap, BTreeSet};

use futures_util::stream::{FuturesUnordered, StreamExt};
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::model::FirstStart;
use crate::seed::run::owning::{self, unwritten::Unwritten};

/// What first starting `started` came to. Each part, with the adapter in front of it and
/// either of them that is one of `started`, is waited on within install's patience, and
/// its claim asked as soon as its own wait ends, one open to the household that answers that
/// nobody owns it closed to it first and opened again once lemonfiber holds it, each of
/// `revoked` taken as not lemonfiber's; a wait that runs out stops the part again with why, but
/// one the baseline records as lemonfiber's, whose adapter is asked who holds it: claimed as
/// any other where it answers for certain, and left running, said unchecked, where it does not.
/// Every proof owed what is left running is asked once each claim is. Beside it, each service a
/// stop addressed, and each the engine, asked after a stop, says no longer runs of those `live`
/// held running when the start ended.
pub(super) async fn claimed_as_ready(
    ctx: &Ctx,
    manifest: &Manifest,
    (started, revoked): (&[String], &[String]),
    live: &super::Containers,
) -> (FirstStart, BTreeSet<String>) {
    let mut first = FirstStart::default();
    if started.is_empty() {
        return (first, BTreeSet::new());
    }
    let patience = crate::patience::Patience::within(ctx.patience);
    let (none, kept) = (&super::Containers::default(), &BTreeSet::new());
    let mut waits: FuturesUnordered<_> = units(ctx, manifest, started)
        .into_iter()
        .map(|unit| async move {
            let unran =
                crate::app::engine::came_up_within(ctx, manifest, none, &unit, patience, kept)
                    .await;
            (unit, unran)
        })
        .collect();
    let (mut stopped, mut halted): (BTreeSet<String>, BTreeSet<String>) = Default::default();
    while let Some((unit, unran)) = waits.next().await {
        let unit: Vec<String> = unit
            .into_iter()
            .filter(|service| !stopped.contains(service))
            .collect();
        let unready = (!unran.is_empty()).then(|| {
            unran
                .iter()
                .map(|one| format!("{} did not come up: {}", one.service, one.because))
                .collect::<Vec<_>>()
                .join("; ")
        });
        let shut = if unready.is_none() {
            Box::pin(owning::shut_among(ctx, &unit)).await
        } else {
            owning::Among::default()
        };
        first.opened.extend(shut.said);
        first
            .opened
            .extend(shut.unwritten.iter().map(Unwritten::said));
        let nobodys = shut.unwritten.into_iter().map(|one| one.part);
        let revoked: Vec<String> = revoked.iter().cloned().chain(nobodys).collect();
        let reached = super::claimed(ctx, &mut first, &unit, (unready.as_deref(), &revoked)).await;
        if let Some(unopened) = shut.unopened {
            let opened = Box::pin(owning::followed(ctx, &unopened)).await;
            first.opened.extend(opened);
        }
        if !reached.is_empty() {
            stopped.extend(reached);
            let gone = super::Containers::listed(ctx).await.map(|now| {
                live.living()
                    .into_iter()
                    .filter(|service| !now.live(service))
                    .collect::<Vec<_>>()
            });
            halted.extend(gone.unwrap_or_default());
        }
    }
    halted.extend(stopped);
    let gone: Vec<String> = halted.iter().cloned().collect();
    let left = super::left(started, &gone, &first);
    super::proved(ctx, &mut first, &left).await;
    (first, halted)
}

/// `started` grouped so each part shares one group with the adapter in front of it, read
/// among every service, held back and owed a proof kept, as its claim is.
fn units(ctx: &Ctx, manifest: &Manifest, started: &[String]) -> Vec<Vec<String>> {
    let fillers = crate::app::engine::every_filler(ctx, manifest);
    let mut units: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for service in started {
        let speaker = fillers
            .services()
            .find(|filler| &filler.id == service)
            .map_or(service, |filler| {
                &fillers.fronting(filler).unwrap_or(filler).id
            })
            .clone();
        units.entry(speaker).or_default().push(service.clone());
    }
    units.into_values().collect()
}

#[cfg(test)]
mod tests;
