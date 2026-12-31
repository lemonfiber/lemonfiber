//! The media server as the core asks it: over the contracts the service filling it
//! speaks, or, where it speaks none, through the adapter this build holds for the
//! bundled server.
//!
//! The media server is whatever fills the identity source, and both of its capabilities
//! are asked of that one service. A service that speaks a capability's contract is asked
//! over it and no other way.

use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::Contracted;
use lemonfiber_manifest::Manifest;

use crate::app::ctx::Keeping;
use crate::app::plugins::conformance;
use crate::app::Ctx;
use crate::ports::media::TitleKind;
use crate::wiring::{Filler, Fillers};

use super::media::{fillers_here, MediaServer, IDENTITY};

/// The media server's two capabilities, each as the service filling it answers.
#[derive(Clone)]
pub(crate) struct Media {
    /// Who the household is.
    pub identity: Arc<dyn source::Fills>,
    /// What the household holds and watches.
    pub serve: Arc<dyn serve::Fills>,
}

/// Both of the media server's capabilities, as members reach them: nothing where either
/// cannot be asked, or the media server is a part claimed against an account outside the
/// house that is not yet the household's.
pub(crate) async fn media(ctx: &Ctx, manifest: &Manifest) -> Option<Media> {
    let fillers = fillers_here(ctx, manifest);
    let server = provider(&fillers, serve::CAPABILITY)?;
    let kept_off = crate::seed::run::owning::kept_off_here(ctx, &fillers);
    if crate::seed::run::owning::off(&fillers, server, &kept_off) {
        return None;
    }
    Some(Media {
        identity: identified(ctx, &fillers).await?,
        serve: served(ctx, &fillers).await?,
    })
}

/// Who the household is, or nothing where the media server cannot be asked.
pub(crate) async fn identity(ctx: &Ctx, manifest: &Manifest) -> Option<Arc<dyn source::Fills>> {
    identified(ctx, &fillers_here(ctx, manifest)).await
}

/// What the household holds and watches, or nothing where the media server cannot be
/// asked.
pub(crate) async fn serving(ctx: &Ctx, manifest: &Manifest) -> Option<Arc<dyn serve::Fills>> {
    served(ctx, &fillers_here(ctx, manifest)).await
}

/// What the service filling `media.serve` holds, asked over that contract: nothing where
/// no one service is settled on for it, it is a part claimed against an account outside
/// the house that is not yet the household's, or it cannot be asked over the contract.
pub(crate) async fn filling_serve(ctx: &Ctx, manifest: &Manifest) -> Option<Arc<dyn serve::Fills>> {
    filled_serve(ctx, &fillers_here(ctx, manifest)).await
}

/// Every kind of title the service filling `media.serve` declares in its `media_types`,
/// none where no one service is settled on for it.
pub(crate) fn filling_serve_kinds(ctx: &Ctx, manifest: &Manifest) -> Vec<TitleKind> {
    fillers_here(ctx, manifest)
        .filling(serve::CAPABILITY)
        .map(|(filler, _)| TitleKind::declared(&filler.media_types))
        .unwrap_or_default()
}

/// The service filling `media.serve`, where one does.
pub(crate) fn served_by(ctx: &Ctx, manifest: &Manifest) -> Option<String> {
    provider(&fillers_here(ctx, manifest), serve::CAPABILITY).map(|filler| filler.id.clone())
}

/// What the media server filling `media.serve` is called in front of an operator: the
/// service an adapter fills it for, where one does.
pub(crate) fn server_named(ctx: &Ctx, manifest: &Manifest) -> Option<String> {
    let fillers = fillers_here(ctx, manifest);
    let filler = provider(&fillers, serve::CAPABILITY)?;
    Some(named(&fillers, filler))
}

/// What the service [`filling_serve`] asks is called in front of an operator.
pub(crate) fn filling_serve_named(ctx: &Ctx, manifest: &Manifest) -> Option<String> {
    let fillers = fillers_here(ctx, manifest);
    let (filler, _) = fillers.filling(serve::CAPABILITY)?;
    Some(named(&fillers, filler))
}

/// What `filler` is called in front of an operator: the service it fronts, where it
/// fronts one.
fn named(fillers: &Fillers, filler: &Filler) -> String {
    fillers.fronted_by(filler).unwrap_or(filler).name.clone()
}

/// The minor the service asked for `capability` declares for its contract at `major`: the
/// media server where it provides the capability, the one service filling it otherwise;
/// none where nothing is asked for it or what is speaks no such contract.
pub(crate) fn declared(fillers: &Fillers, capability: &str, major: u32) -> Option<u32> {
    provider(fillers, capability)
        .or_else(|| fillers.filling(capability).map(|(filler, _)| filler))?
        .declares(capability, major)
}

/// The media server, where it provides `capability`.
fn provider<'f>(fillers: &'f Fillers, capability: &str) -> Option<&'f Filler> {
    let (filler, _) = fillers.filling(IDENTITY)?;
    filler
        .provides
        .iter()
        .any(|provided| provided == capability)
        .then_some(filler)
}

async fn identified(ctx: &Ctx, fillers: &Fillers) -> Option<Arc<dyn source::Fills>> {
    provider(fillers, source::CAPABILITY)?;
    let server = MediaServer::of(fillers)?;
    Box::pin(server.identifying(ctx)).await
}

async fn filled_serve(ctx: &Ctx, fillers: &Fillers) -> Option<Arc<dyn serve::Fills>> {
    let (filler, _) = fillers.filling(serve::CAPABILITY)?;
    let kept_off = crate::seed::run::owning::kept_off_here(ctx, fillers);
    if crate::seed::run::owning::off(fillers, filler, &kept_off) {
        return None;
    }
    match MediaServer::at(fillers, filler) {
        Some(server) => server.administering(ctx).await,
        None => asked_to_serve(ctx, filler).await,
    }
}

/// `filler` asked over `media.serve`, where it can be.
pub(crate) async fn asked_to_serve(ctx: &Ctx, filler: &Filler) -> Option<Arc<dyn serve::Fills>> {
    asked_to_serve_with(ctx, filler, None).await
}

/// [`asked_to_serve`], for a `filler` that signs in with the credential recorded for
/// `credential`.
pub(super) async fn asked_to_serve_with(
    ctx: &Ctx,
    filler: &Filler,
    credential: Option<&str>,
) -> Option<Arc<dyn serve::Fills>> {
    let contract = (serve::CAPABILITY, serve::MAJOR);
    match Box::pin(spoken_with(ctx, filler, contract, credential)).await {
        Spoken::Over(adapter) => Some(Arc::new(serve::Adapter(adapter))),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

async fn served(ctx: &Ctx, fillers: &Fillers) -> Option<Arc<dyn serve::Fills>> {
    provider(fillers, serve::CAPABILITY)?;
    let server = MediaServer::of(fillers)?;
    Box::pin(server.administering(ctx)).await
}

/// How a service is asked for one capability's contract.
pub(crate) enum Spoken {
    /// Over the contract, every answer outside it kept against the plugin.
    Over(Contracted),
    /// Not at all: it speaks the contract and has an answer kept against it as outside
    /// it, or cannot be reached.
    Unanswered,
    /// It speaks no contract for the capability, so this build's own adapter is the way.
    Not,
}

/// How `filler` is asked for `capability` at `major`, saying once why its plugin is asked
/// nothing where an answer is kept against it.
pub(crate) async fn spoken(ctx: &Ctx, filler: &Filler, capability: &str, major: u32) -> Spoken {
    spoken_with(ctx, filler, (capability, major), None).await
}

/// [`spoken`], for a `filler` that signs in with the credential recorded for `credential`:
/// not asked where nobody asks for it now and its upstream refused that one when it was last
/// asked.
///
/// Whoever is kept out of older data is asked about whatever is kept against the adapter, and
/// what it answers then is kept against it no more than that: it may still be starting, and an
/// answer that does not read leaves the service stopped.
pub(super) async fn spoken_with(
    ctx: &Ctx,
    filler: &Filler,
    (capability, major): (&str, u32),
    credential: Option<&str>,
) -> Spoken {
    if !filler.contracted(capability, major) {
        return Spoken::Not;
    }
    let Some(named) = filler.brought_by() else {
        return Spoken::Unanswered;
    };
    if ctx.keeping == Keeping::Inside {
        let adapter = crate::plugin::reaching::filling(ctx, filler).await;
        return adapter.map_or(Spoken::Unanswered, Spoken::Over);
    }
    if let Some(why) = conformance::against(ctx, named, capability) {
        ctx.said_once(&why).await;
        return Spoken::Unanswered;
    }
    if ctx.asker.is_nobody() && credential.is_some_and(|one| super::last_refused(ctx, one)) {
        return Spoken::Unanswered;
    }
    let witness = conformance::witness(ctx, named, capability, credential);
    match crate::plugin::reaching::filling(ctx, filler).await {
        Ok(adapter) => Spoken::Over(adapter.witnessed_by(witness)),
        Err(_) => Spoken::Unanswered,
    }
}

#[cfg(test)]
mod tests;
