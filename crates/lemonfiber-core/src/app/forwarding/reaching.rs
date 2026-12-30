//! The egress guard and every torrent client inside it, each over its contract.

use lemonfiber_contract::capabilities::download::torrent;
use lemonfiber_contract::capabilities::network::egress;

use crate::app::targets::{declared_downloads, spoken, DownloadTarget, Spoken};
use crate::app::Ctx;
use crate::doctor::vpn::{Guard, Pair, Up};
use crate::error::Diagnose as _;
use crate::wiring::{Filler, Fillers};

/// The filler of `network.egress-guard` over its contract, and nothing where none fills
/// it, it speaks no contract or it cannot be asked.
pub(crate) async fn guard(ctx: &Ctx, fillers: &Fillers) -> Option<Box<dyn egress::Fills>> {
    reached(ctx, fillers).await.ok().map(|(asked, _)| asked)
}

/// Whether the guard among `fillers` says its tunnel is up, asked over its contract.
pub(crate) async fn up(ctx: &Ctx, fillers: &Fillers) -> Up {
    let (asked, holding) = match reached(ctx, fillers).await {
        Ok(reached) => reached,
        Err(why) => return Up::Unasked(why),
    };
    match asked.up().await {
        Ok(true) => Up::Up,
        Ok(false) => Up::Down(Guard {
            id: holding.id.clone(),
            name: holding.name.clone(),
        }),
        Err(failure) => Up::Unasked(format!(
            "{} gave no answer within its contract: {}",
            holding.name,
            failure.problem().summary
        )),
    }
}

/// The filler of `network.egress-guard` over its contract with the service holding its
/// tunnel, or why it cannot be asked over it.
async fn reached<'f>(
    ctx: &Ctx,
    fillers: &'f Fillers,
) -> Result<(Box<dyn egress::Fills>, &'f Filler), String> {
    let Some((filler, _)) = fillers.filling(egress::CAPABILITY) else {
        return Err(format!("no one service fills {}", egress::CAPABILITY));
    };
    let holding = fillers.fronted_by(filler).unwrap_or(filler);
    match spoken(ctx, filler, egress::CAPABILITY, egress::MAJOR).await {
        Spoken::Over(adapter) => Ok((Box::new(egress::Adapter(adapter)), holding)),
        Spoken::Unanswered => Err(format!(
            "{} cannot be reached over its contract, or answered outside it before",
            holding.name
        )),
        Spoken::Not => Err(format!(
            "{} speaks no contract for {}",
            holding.name,
            egress::CAPABILITY
        )),
    }
}

/// A filler of `download.torrent` inside the guard.
pub(crate) struct Inside {
    /// The id its container runs under.
    pub service: String,
    /// The client over `download.torrent`, or nothing where it cannot be asked.
    pub client: Option<Box<dyn torrent::Fills>>,
}

/// Every filler of `download.torrent` that takes `network.via` the guard, itself or
/// through the upstream it fronts, in the order they are declared.
pub(crate) async fn inside(ctx: &Ctx, fillers: &Fillers) -> Vec<Inside> {
    let declared = declared_downloads(ctx, fillers).await;
    fillers
        .services()
        .filter(|filler| fills_torrent(filler) && takes_guard(fillers, filler))
        .map(|filler| Inside {
            service: filler.id.clone(),
            client: declared
                .iter()
                .find(|one| one.id == filler.id)
                .and_then(|one| one.target.as_ref())
                .and_then(DownloadTarget::torrent),
        })
        .collect()
}

/// The guard among `fillers` that holds the tunnel, and the torrent client whose container
/// runs in its network: the one that fills `download.torrent` where it does, and otherwise
/// the first declared.
pub(crate) fn standing(fillers: &Fillers) -> Option<Pair> {
    let (guard, _) = fillers.filling(egress::CAPABILITY)?;
    let gateway = fillers.fronted_by(guard).unwrap_or(guard);
    let client = fillers
        .filling(torrent::CAPABILITY)
        .map(|(filler, _)| filler)
        .into_iter()
        .chain(fillers.services().filter(|filler| fills_torrent(filler)))
        .find_map(|filler| within(fillers, filler))?;
    Some(Pair {
        gateway: gateway.id.clone(),
        client: client.id.clone(),
        gateway_name: gateway.name.clone(),
        client_name: client.name.clone(),
    })
}

fn fills_torrent(filler: &Filler) -> bool {
    filler
        .provides
        .iter()
        .any(|provided| provided == torrent::CAPABILITY)
}

fn takes_guard(fillers: &Fillers, filler: &Filler) -> bool {
    within(fillers, filler).is_some()
}

/// The service that takes `network.via` the guard: the upstream `filler` fronts, or `filler`.
fn within<'f>(fillers: &'f Fillers, filler: &'f Filler) -> Option<&'f Filler> {
    fillers
        .fronted_by(filler)
        .into_iter()
        .chain(std::iter::once(filler))
        .find(|one| one.via.as_deref() == Some(egress::CAPABILITY))
}

#[cfg(test)]
mod tests;
