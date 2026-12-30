//! The check on the keys the stream guard refuses, and the readings it is built from.

use std::sync::Arc;

use lemonfiber_contract::capabilities::stream::guard as contract;

use crate::app::keeping_out;
use crate::app::targets::{fillers_here, spoken, Spoken};
use crate::app::Ctx;
use crate::doctor::deferred::Deferred;
use crate::doctor::keeping_out::{holder, Beside, Guard, GuardedKeysCheck};
use crate::doctor::{Category, Check, CHECK_BUDGET};
use crate::ports::service::Guarding;

/// Whether the stream guard refuses the keys the core made at the media server, and who
/// tried one there, built when it runs, so both are asked over their contracts.
pub(in crate::app::engine::diagnosis) fn guarded_keys(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            let guard = Box::pin(guard(&ctx, &manifest)).await;
            Box::new(GuardedKeysCheck::new(guard)) as Box<dyn Check>
        }
    })
}

/// The stream guard as the core asks it and the keys it is to refuse, where the stack runs
/// one: a guard that refuses none is asked nothing.
///
/// # Errors
///
/// Why none is asked, where several guard and none is chosen.
async fn guard(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Result<Option<Guard>, String> {
    let fillers = fillers_here(ctx, manifest);
    let Some((guarding, _)) = fillers.filling(contract::CAPABILITY) else {
        return keeping_out::undecided(&fillers).map_or(Ok(None), Err);
    };
    let keeps = keeping_out::keeps(guarding);
    let plugin = guarding.brought_by().map(str::to_owned);
    let beside = keeping_out::beside(ctx, &fillers)
        .await
        .into_iter()
        .map(|one| Beside {
            said: keeping_out::untold(one),
            plugin: one.brought_by().map(str::to_owned),
        })
        .collect();
    if !keeps {
        return Ok(Some(Guard {
            plugin,
            keeps,
            service: None,
            keys: Vec::new(),
            whole: true,
            beside,
        }));
    }
    let asked = spoken(ctx, guarding, contract::CAPABILITY, contract::MAJOR);
    let service = match Box::pin(asked).await {
        Spoken::Over(adapter) => Some(Arc::new(contract::Adapter(adapter)) as Arc<dyn Guarding>),
        Spoken::Unanswered | Spoken::Not => None,
    };
    let filed = Box::pin(keeping_out::filed(ctx, &fillers)).await;
    Ok(Some(Guard {
        plugin,
        keeps,
        service,
        keys: filed
            .keys
            .into_iter()
            .map(|(app, key)| (holder(app), key))
            .collect(),
        whole: filed.whole,
        beside,
    }))
}
