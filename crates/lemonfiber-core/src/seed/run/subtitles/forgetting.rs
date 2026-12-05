//! Asking a subtitle finder to forget each item a watched curator no longer holds, once
//! the curator's library has settled without it.
//!
//! The libraries are read at a pace of their own rather than in a seed pass: a seed pass
//! comes when the operator or a changed setting asks for one, so two of them can be
//! seconds apart and say nothing about whether an item is gone. A curator answering an
//! empty or partial library while it restarts is the case the settling exists for: an
//! empty read changes nothing, and an item is forgotten only once two reads at least
//! the settle interval apart, after one that held it, have each answered without it: the
//! operator's `LEMONFIBER_SUBTITLE_SETTLE_MINUTES`, an hour where none is recorded.

use std::collections::{BTreeMap, BTreeSet};

use crate::ports::service::Pipeline as _;
use lemonfiber_contract::capabilities::subtitles::fetch;
use serde::{Deserialize, Serialize};

use super::super::Ctx;
use super::handing;
use crate::ports::media::Kind;
use crate::ports::service::{Failure, SubtitledItem};
use crate::wiring::{Address, Filler, Fillers};

/// What lemonfiber keeps of one curator's library, as a finder watching it last read it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Library {
    /// Each item the last read holding any item held, by the curator's id for it.
    #[serde(default)]
    pub(crate) held: BTreeSet<i64>,
    /// Each item a read after one that held it answered without, with when that read was
    /// made, in whole Unix seconds.
    #[serde(default)]
    pub(crate) missed: BTreeMap<i64, u64>,
}

/// `before` once a read made at `now` held `holds`, and each item due to be forgotten: one
/// this read missed that a read at least `settle` seconds before it missed too. An item this
/// read holds is missed no longer.
pub(crate) fn settled(
    before: &Library,
    holds: BTreeSet<i64>,
    now: u64,
    settle: u64,
) -> (Library, Vec<i64>) {
    let mut missed: BTreeMap<i64, u64> = before
        .missed
        .iter()
        .filter(|(id, _)| !holds.contains(id))
        .map(|(id, at)| (*id, *at))
        .collect();
    for id in before.held.iter().filter(|id| !holds.contains(id)) {
        missed.entry(*id).or_insert(now);
    }
    let due = missed
        .iter()
        .filter(|(_, at)| now.saturating_sub(**at) >= settle)
        .map(|(id, _)| *id)
        .collect();
    (
        Library {
            held: holds,
            missed,
        },
        due,
    )
}

/// One pass at the libraries' own pace, as the guard asks for it: nothing on a rehearsal,
/// before the settle interval has passed since the last read, or where the stack cannot be read;
/// otherwise each item settled gone forgotten, each forget said in a sentence.
pub(crate) async fn forget_settled(ctx: &Ctx) {
    if ctx.dry_run {
        return;
    }
    let now = ctx.seconds();
    let settle = crate::settings::subtitle_settle(ctx);
    let last = handing::read_kept(ctx).libraries_read;
    if last.is_some_and(|at| now.saturating_sub(at) < settle) {
        return;
    }
    let Some(fillers) = super::super::settled_fillers(ctx) else {
        return;
    };
    for said in forget_gone(ctx, &fillers, now, settle).await {
        ctx.narrator.say(&said).await;
    }
}

/// Read, at `now`, the library of each curator every finder in `fillers` watches, ask the
/// finder to forget each item settled gone, and keep what was read: what was forgotten and
/// what could not be, a sentence each. A forget that failed stays missed, so the next read
/// asks again.
pub(super) async fn forget_gone(
    ctx: &Ctx,
    fillers: &Fillers,
    now: u64,
    settle: u64,
) -> Vec<String> {
    let kept = handing::read_kept(ctx).libraries;
    let mut read: Vec<(String, String, Library)> = Vec::new();
    let mut said = Vec::new();
    for watching in super::watching(fillers) {
        let Some(finder) = super::finder(ctx, watching.asker).await else {
            continue;
        };
        let name = &watching.asker.name;
        for (curator, which, at) in &watching.curators {
            let Some(holds) = holding(ctx, fillers, finder.as_ref(), curator, *which, at).await
            else {
                continue;
            };
            let before = kept
                .get(&watching.asker.id)
                .and_then(|curators| curators.get(&curator.id))
                .cloned()
                .unwrap_or_default();
            let (mut library, due) = settled(&before, holds, now, settle);
            for id in due {
                match finder
                    .forget(SubtitledItem {
                        which: *which,
                        id,
                        episode: None,
                    })
                    .await
                {
                    Ok(()) => {
                        library.missed.remove(&id);
                        said.push(forgot(name, &curator.name, id));
                    }
                    Err(Failure::Unsupported { .. }) => break,
                    Err(failure) => said.push(unforgotten(name, &curator.name, id, &failure)),
                }
            }
            read.push((watching.asker.id.clone(), curator.id.clone(), library));
        }
    }
    handing::update(ctx, move |kept| {
        kept.libraries_read = Some(now);
        for (finder, curator, library) in read {
            kept.libraries
                .entry(finder)
                .or_default()
                .insert(curator, library);
        }
    })
    .await;
    said
}

/// Each item `curator`, filing `which` and reached at `at`, holds: nothing where `finder`
/// does not answer watching it there, so its ids are not the finder's to forget, where its
/// library cannot be read, or where it answers no item at all.
async fn holding(
    ctx: &Ctx,
    fillers: &Fillers,
    finder: &dyn fetch::Fills,
    curator: &Filler,
    which: Kind,
    at: &Address,
) -> Option<BTreeSet<i64>> {
    if !super::watched_at(finder, which, at).await {
        return None;
    }
    let curate = super::super::curating::curated(ctx, fillers, curator).await?;
    let holds: BTreeSet<i64> = curate
        .library(which.into())
        .await
        .ok()?
        .iter()
        .map(|item| item.id)
        .collect();
    (!holds.is_empty()).then_some(holds)
}

/// What forgetting the subtitles of the item `id` that `curator` no longer holds is said
/// as, of the finder `finder`.
fn forgot(finder: &str, curator: &str, id: i64) -> String {
    format!("{finder} removed the subtitles of item {id}, which {curator} no longer holds")
}

/// What a forget `finder` failed with `failure` is said as.
fn unforgotten(finder: &str, curator: &str, id: i64, failure: &Failure) -> String {
    format!(
        "{finder} did not remove the subtitles of item {id}, which {curator} no longer holds, \
         and is asked again at the next read: {failure}"
    )
}

#[cfg(test)]
mod tests;
