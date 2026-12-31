//! The checks that ask the decline service, each built when it runs.

use std::sync::Arc;

use lemonfiber_contract::capabilities::invite::decline;

use crate::app::Ctx;
use crate::doctor::declining::{Dating, Decline, DeclineKeyCheck, KeyDates};
use crate::doctor::deferred::Deferred;
use crate::doctor::locked_out::{Locked, LockedOutCheck};
use crate::doctor::{Category, Check, CHECK_BUDGET};

/// Whether the decline service's key was used for anything the service did not record,
/// built when it runs, so the media server that dates the key is asked over its contract
/// where it speaks it.
pub(in crate::app::engine::diagnosis) fn declined(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move { Box::new(DeclineKeyCheck::new(decline(&ctx, &manifest).await)) as Box<dyn Check> }
    })
}

/// Which accounts are locked after wrong passwords, built when it runs, so the decline service
/// and the media server are asked over their contracts.
pub(in crate::app::engine::diagnosis) fn locked_out(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move { Box::new(LockedOutCheck::new(locked(&ctx, &manifest).await)) as Box<dyn Check> }
    })
}

/// The decline service, where the stack runs one, and the accounts it lets in again.
async fn locked(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Option<Locked> {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let (service, _) = fillers.filling(decline::CAPABILITY)?;
    let household = crate::app::members::household(ctx).await;
    let containers = ctx.seams.engine.list(&ctx.settings.project).await;
    Some(Locked {
        id: service.id.clone(),
        made: containers.is_ok_and(|held| held.iter().any(|one| one.service == service.id)),
        service: Arc::new(crate::doctor::locked_out::starting::Running(ctx.clone())),
        server: crate::app::targets::served_by(ctx, manifest),
        household,
        resets: crate::household::locked::resets(ctx),
        now: ctx.stamp(),
    })
}

/// The decline service as the core asks it and the media server that dates its key, where
/// the stack runs one it can ask.
async fn decline(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Option<Decline> {
    crate::app::invite::declining::service(&manifest.services)?;
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let service = crate::app::invite::declining::asked(ctx, &fillers).await;
    let keys = match crate::app::targets::declined_server(&fillers) {
        Some(server) => server.administering(ctx).await,
        None => None,
    };
    Some(Decline {
        service,
        keys: keys.map(|server| Arc::new(Dating(server)) as Arc<dyn KeyDates>),
    })
}
