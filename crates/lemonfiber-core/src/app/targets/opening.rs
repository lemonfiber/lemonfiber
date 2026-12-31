//! Asking a service over its contract.
//!
//! Each reader here finds the service a read is made of among the fillers and hands back
//! the adapter that answers for it. Absent where that adapter cannot be asked yet, which
//! is a service still starting rather than a fault.

use std::sync::Arc;

use lemonfiber_contract::capabilities::books;
use lemonfiber_contract::capabilities::indexer::search;
use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::music;
use lemonfiber_contract::capabilities::request::intake;

use crate::app::Ctx;
use crate::collected::{Collector, Medium};
use crate::ports::service::UsenetAccounts;
use crate::wiring::{Filler, Fillers};

use crate::ports::media::{Kind, TitleKind};

use super::curators::curator_targets;
use super::downloads::{download_targets, DownloadTarget};
use super::filled::{spoken, Spoken};
use super::media::fillers_here;

/// The server the decline service acts on: the one that holds the household's accounts, so
/// whoever is invited chooses a password where they sign in, whichever server that is now.
pub(crate) fn declined_server(fillers: &Fillers) -> Option<super::MediaServer> {
    super::MediaServer::of(fillers)
}

/// Every other media server here that lemonfiber speaks to: what the decline service acted on
/// before the household moved, where that is still installed.
pub(crate) fn declined_before(
    fillers: &Fillers,
    now: Option<&super::MediaServer>,
) -> Vec<super::MediaServer> {
    use lemonfiber_contract::capabilities::identity::source;
    fillers
        .services()
        .filter(|one| now.is_none_or(|now| one.id != now.filler.id))
        .filter(|one| one.contracted(source::CAPABILITY, source::MAJOR))
        .filter_map(|one| super::MediaServer::at(fillers, one))
        .collect()
}

/// One curator a read can be made against: the kind it files, the curator over its
/// contract, and the name a report calls it by.
pub(crate) struct OpenCurator<K = TitleKind> {
    /// The service's display name, as a report names where a fact came from.
    pub name: String,
    /// The kind it files.
    pub kind: K,
    /// The curator, asked through the adapter in front of it.
    pub service: Arc<dyn curate::Fills>,
}

/// Every curator filing a kind: those that can be asked, and the name of each whose
/// adapter cannot be asked yet.
pub(crate) struct Curators {
    /// Each curator that can be asked, ready to be asked something.
    pub open: Vec<OpenCurator>,
    /// The name of each curator whose adapter cannot be asked yet.
    pub unasked: Vec<String>,
}

/// Every curator filing a kind, split into those that can be asked and those that cannot
/// be asked yet.
pub(crate) async fn every_curator(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Curators {
    let fillers = fillers_here(ctx, manifest);
    let mut curators = Curators {
        open: Vec::new(),
        unasked: Vec::new(),
    };
    let filing = curator_targets(ctx, &fillers).await.into_iter();
    for (kind, target) in filing.filter_map(|target| Some((target.kind?, target))) {
        match target.asked {
            Some(service) => curators.open.push(OpenCurator {
                name: target.name,
                kind,
                service,
            }),
            None => curators.unasked.push(target.name),
        }
    }
    curators
}

/// Every curator that can be asked, ready to be asked something.
///
/// One whose adapter cannot be asked yet is left out: a service still coming up holds
/// nothing to report to the callers here. A trace, which names each curator it could not
/// read, asks [`every_curator`] instead.
pub(crate) async fn open_curators(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Vec<OpenCurator> {
    every_curator(ctx, manifest).await.open
}

/// Every curator of video that can be asked, as [`open_curators`] opens it.
pub(crate) async fn open_video_curators(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Vec<OpenCurator<Kind>> {
    open_curators(ctx, manifest)
        .await
        .into_iter()
        .filter_map(|curator| {
            Some(OpenCurator {
                name: curator.name,
                kind: curator.kind.video()?,
                service: curator.service,
            })
        })
        .collect()
}

/// What reading the household's requests needs: the request service, asked as its
/// owner, whose reads see every member's requests.
pub(crate) struct HouseholdAccess {
    /// The request service.
    pub requests: Arc<dyn intake::Fills>,
}

/// The request service to read the household from, or nothing where there is no media
/// server for it to authenticate the household against or [`requests_from`] finds none.
///
/// The household view treats either as nothing to report rather than a fault: a stack
/// without a request service has no household requests, and one not yet set up has
/// nobody to have asked for anything.
pub(crate) async fn household_requests(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Option<HouseholdAccess> {
    let fillers = fillers_here(ctx, manifest);
    super::media::MediaServer::of(&fillers)?;
    requests_from(ctx, &fillers).await
}

/// Whatever among `fillers` fills `request.intake`, asked over its contract: nothing
/// where nothing here fills it or it cannot be asked over it.
pub(crate) async fn requests_from(ctx: &Ctx, fillers: &Fillers) -> Option<HouseholdAccess> {
    let requests = requests_as_owner(ctx, request_service(fillers)?).await?;
    Some(HouseholdAccess { requests })
}

/// The service filling `request.intake` among `fillers`, as the ask for it settles or as
/// the one service providing it.
pub(crate) fn request_service(fillers: &Fillers) -> Option<&Filler> {
    fillers
        .filling(intake::CAPABILITY)
        .map(|(filler, _)| filler)
}

/// The request service `filler` is, asked as its owner over `request.intake`: nothing
/// where it does not speak the contract or cannot be asked over it.
pub(crate) async fn requests_as_owner(
    ctx: &Ctx,
    filler: &Filler,
) -> Option<Arc<dyn intake::Fills>> {
    match spoken(ctx, filler, intake::CAPABILITY, intake::MAJOR).await {
        Spoken::Over(adapter) => Some(Arc::new(intake::Adapter(adapter))),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

/// The curator filling `medium`'s capability among `fillers`, as the stack settles it,
/// asked over its contract, with the id of the service it fronts: nothing where nothing
/// here fills it or it cannot be asked.
pub(crate) async fn collector(
    ctx: &Ctx,
    fillers: &Fillers,
    medium: Medium,
) -> Option<(String, Collector)> {
    let (capability, major) = match medium {
        Medium::Music => (music::curate::CAPABILITY, music::curate::MAJOR),
        Medium::Books => (books::curate::CAPABILITY, books::curate::MAJOR),
    };
    let (filler, _) = fillers.filling(capability)?;
    let Spoken::Over(adapter) = spoken(ctx, filler, capability, major).await else {
        return None;
    };
    Some((
        filler.id.clone(),
        match medium {
            Medium::Music => Collector::Music(Arc::new(music::curate::Adapter(adapter))),
            Medium::Books => Collector::Books(Arc::new(books::curate::Adapter(adapter))),
        },
    ))
}

/// The first Usenet download client among `fillers`, as a reader of the accounts behind
/// it.
///
/// Nothing where there is no Usenet client, or where no adapter of its plugin can be asked
/// for it.
pub(crate) async fn usenet_client(ctx: &Ctx, fillers: &Fillers) -> Option<Arc<dyn UsenetAccounts>> {
    let client: Box<dyn UsenetAccounts> = download_targets(ctx, fillers)
        .await
        .iter()
        .find_map(DownloadTarget::usenet)?;
    Some(Arc::from(client))
}

/// The indexer the stack searches through, asked over `indexer.search`: the service
/// filling it as the stack settles it, and nothing where nothing here fills it or it
/// cannot be asked over it.
///
/// It is the one that knows how the indexers have been behaving.
pub(crate) async fn indexer_aggregator(ctx: &Ctx, fillers: &Fillers) -> Option<search::Adapter> {
    let (filler, _) = fillers.filling(search::CAPABILITY)?;
    match spoken(ctx, filler, search::CAPABILITY, search::MAJOR).await {
        Spoken::Over(adapter) => Some(search::Adapter(adapter)),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

#[cfg(test)]
mod tests;
