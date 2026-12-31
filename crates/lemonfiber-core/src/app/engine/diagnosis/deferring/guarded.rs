//! The check on the keys the stream guard refuses, and the readings it is built from.

use std::sync::Arc;

use lemonfiber_contract::capabilities::stream::guard as contract;

use crate::app::keeping_out;
use crate::app::targets::{managed_fillers, project_directory, spoken, MediaServer, Spoken};
use crate::app::Ctx;
use crate::app_keys::GATE_APP;
use crate::doctor::deferred::Deferred;
use crate::doctor::keeping_out::{holder, Beside, Contested, Guard, GuardedKeysCheck, Key};
use crate::doctor::{Category, Check, CHECK_BUDGET};
use crate::ports::service::Guarding;
use crate::wiring::Fillers;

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
            let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
            let fillers = managed_fillers(&ctx, &manifest, project.as_deref());
            let guard = Box::pin(guard(&ctx, &fillers)).await;
            let theirs = Box::pin(keeping_out::theirs(&ctx, &fillers)).await;
            let theirs = theirs.into_iter().map(|one| one.said).collect();
            Box::new(GuardedKeysCheck::new(guard, theirs)) as Box<dyn Check>
        }
    })
}

/// The stream guard as the core asks it and the keys it is to refuse, where the stack runs
/// one lemonfiber manages: a guard that refuses none is asked nothing.
///
/// # Errors
///
/// Which guards there are, where several guard and none is chosen.
async fn guard(ctx: &Ctx, fillers: &Fillers) -> Result<Option<Guard>, Contested> {
    let Some((guarding, _)) = fillers.filling(contract::CAPABILITY) else {
        let contested = keeping_out::undecided(fillers).zip(keeping_out::choosing(fillers));
        return contested.map_or(Ok(None), |(said, choosing)| {
            Err(Contested { said, choosing })
        });
    };
    let keeps = keeping_out::keeps(guarding);
    let plugin = guarding.brought_by().map(str::to_owned);
    let beside = keeping_out::beside(ctx, fillers)
        .await
        .into_iter()
        .map(|one| Beside {
            said: keeping_out::untold(one),
            plugin: one.brought_by().map(str::to_owned),
            choosing: keeping_out::choose(one),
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
    let filed = Box::pin(keeping_out::filed(ctx, fillers)).await;
    Ok(Some(Guard {
        plugin,
        keeps,
        service,
        keys: keys(ctx, fillers, &filed),
        whole: filed.whole,
        beside,
    }))
}

/// Each key `filed` lists, and each one a media server that did not list what it holds did
/// list when it was last read.
fn keys(ctx: &Ctx, fillers: &Fillers, filed: &keeping_out::Filed) -> Vec<Key> {
    let signed_in = MediaServer::of(fillers).map(|server| server.id().to_owned());
    let key = |server: &str, app: &str, hash: &str| Key {
        holder: holder(app),
        hash: hash.to_owned(),
        former: (app == GATE_APP && signed_in.as_deref() != Some(server))
            .then(|| server.to_owned()),
    };
    let listed = filed.listings.iter().flat_map(|one| {
        let key = &key;
        one.keys
            .iter()
            .map(move |(app, hash)| key(&one.server, app, hash))
    });
    let answered = |server: &str| filed.listings.iter().any(|one| one.server == server);
    let record = keeping_out::made::kept(ctx);
    let remembered = record
        .keys
        .iter()
        .filter(|one| one.listed)
        .filter_map(|one| {
            let server = one.server.as_deref().filter(|server| !answered(server))?;
            Some(key(server, one.app.as_deref()?, &one.key))
        });
    listed.chain(remembered).collect()
}
