//! Removing the subtitles a finder placed for each item a watched curator no longer holds,
//! once the curator's library has settled without it.
//!
//! The libraries are read at a pace of their own rather than in a seed pass: a seed pass
//! comes when the operator or a changed setting asks for one, so two of them can be
//! seconds apart and say nothing about whether an item is gone. A curator answering an
//! empty or partial library while it restarts is the case the settling exists for: an
//! empty read changes nothing, and an item is forgotten only once two reads at least
//! the settle interval apart, after one that held it, have each answered without it: the
//! operator's `LEMONFIBER_SUBTITLE_SETTLE_MINUTES`, an hour where none is recorded.
//!
//! A finder drops an item, and its own record of it, soon after the curator does. What it
//! placed is asked while the item is held and remembered, as [`super::placed`] says, and
//! what is remembered of an item settled gone is removed here, beside asking the finder to
//! forget it.

use std::collections::{BTreeMap, BTreeSet};

use crate::ports::service::Pipeline as _;
use lemonfiber_contract::capabilities::subtitles::fetch;
use lunarlight_problem::plural::s;
use serde::{Deserialize, Serialize};

use super::super::Ctx;
use super::super::connecting::Cleared;
use super::placed::{Known, Seen};
use super::{Told, handing, placed};
use crate::ports::media::Kind;
use crate::ports::service::{CuratorId, Failure, SubtitledItem};
use crate::wiring::{Filler, Fillers};

/// What lemonfiber keeps of one curator's library, as a finder watching it last read it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Library {
    /// Each item the last read holding any item held, by the curator's id for it.
    #[serde(default)]
    pub(crate) held: BTreeSet<CuratorId>,
    /// Each item a read after one that held it answered without, with when that read was
    /// made, in whole Unix seconds.
    #[serde(default, with = "by_id")]
    pub(crate) missed: BTreeMap<CuratorId, u64>,
    /// The catalogue reference the curator last answered each of those items with.
    #[serde(default, with = "by_id", skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) references: BTreeMap<CuratorId, i64>,
}

impl Library {
    /// The item held that is the title `gone` was, under an id of its own, where one is.
    fn held_again(&self, gone: &CuratorId) -> Option<CuratorId> {
        let was = self.references.get(gone)?;
        self.held
            .iter()
            .find(|id| self.references.get(*id) == Some(was))
            .cloned()
    }
}

/// What a library keeps of its items, kept as a list of each id beside it, so an id keeps
/// the form its curator answered it in; a file an earlier build wrote keeps it as an object
/// keyed by the id, and an id there is read as the JSON it was written as.
mod by_id {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::ports::service::CuratorId;

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Kept<T> {
        Listed(Vec<(CuratorId, T)>),
        Keyed(BTreeMap<String, T>),
    }

    pub(super) fn serialize<T: Serialize, S: Serializer>(
        kept: &BTreeMap<CuratorId, T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        kept.iter().collect::<Vec<_>>().serialize(serializer)
    }

    pub(super) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<CuratorId, T>, D::Error> {
        Ok(match Kept::deserialize(deserializer)? {
            Kept::Listed(listed) => listed.into_iter().collect(),
            Kept::Keyed(keyed) => keyed
                .into_iter()
                .map(|(id, kept)| {
                    let read = serde_json::from_str(&id).unwrap_or_else(|_| CuratorId::from(id));
                    (read, kept)
                })
                .collect(),
        })
    }
}

/// `before` once a read made at `now` held `holds`, each with its catalogue reference where
/// the curator answered one, and each item due to be forgotten: one
/// this read missed that a read at least `settle` seconds before it missed too. An item this
/// read holds is missed no longer.
pub(crate) fn settled(
    before: &Library,
    holds: BTreeMap<CuratorId, Option<i64>>,
    now: u64,
    settle: u64,
) -> (Library, Vec<CuratorId>) {
    let mut missed: BTreeMap<CuratorId, u64> = before
        .missed
        .iter()
        .filter(|(id, _)| !holds.contains_key(*id))
        .map(|(id, at)| (id.clone(), *at))
        .collect();
    for id in before.held.iter().filter(|id| !holds.contains_key(*id)) {
        missed.entry(id.clone()).or_insert(now);
    }
    let due = missed
        .iter()
        .filter(|(_, at)| now.saturating_sub(**at) >= settle)
        .map(|(id, _)| id.clone())
        .collect();
    let mut references: BTreeMap<CuratorId, i64> = before
        .references
        .iter()
        .filter(|(id, _)| missed.contains_key(*id))
        .map(|(id, reference)| (id.clone(), *reference))
        .collect();
    let mut held = BTreeSet::new();
    for (id, reference) in holds {
        if let Some(reference) = reference {
            references.insert(id.clone(), reference);
        }
        held.insert(id);
    }
    (
        Library {
            held,
            missed,
            references,
        },
        due,
    )
}

/// One pass at the guard's pace: nothing on a rehearsal, where neither what the finders
/// placed nor the libraries are due to be read, or where the stack cannot be read;
/// otherwise what they placed remembered, and, where the settle interval has passed since
/// the libraries were last read, each item settled gone forgotten, what came of it said.
pub(crate) async fn forget_settled(ctx: &Ctx) {
    if ctx.dry_run {
        return;
    }
    let now = ctx.seconds();
    let settle = crate::settings::subtitle_settle(ctx);
    let kept = handing::read_kept(ctx);
    let due = |last: Option<u64>, every: u64| last.is_none_or(|at| now.saturating_sub(at) >= every);
    let settling = due(kept.libraries_read, settle).then_some(settle);
    if settling.is_none() && !due(kept.placements_read, placed::REMEMBERED_EVERY) {
        return;
    }
    let Some(fillers) = super::super::settled_fillers(ctx) else {
        return;
    };
    for said in pass(ctx, &fillers, kept, now, settling).await {
        ctx.narrator.say(&said).await;
    }
}

/// Ask, at `now`, each finder in `fillers` what it placed, and, where `settling` names the
/// settle interval, read the library of each curator it watches after that and remove the
/// subtitles of each item settled gone. What was read is added to `kept`, and what came of
/// each removal is answered, a sentence each.
///
/// The finder is asked first: an item it no longer answers for by then is one its curator's
/// library, read after it, no longer holds either.
async fn pass(
    ctx: &Ctx,
    fillers: &Fillers,
    mut kept: handing::Kept,
    now: u64,
    settling: Option<u64>,
) -> Vec<String> {
    let mut libraries: Vec<(String, String, Library)> = Vec::new();
    let mut remembered: Vec<(String, Known)> = Vec::new();
    let mut said = Vec::new();
    for watching in super::watching(fillers) {
        let Some(finder) = super::finder(ctx, watching.asker).await else {
            continue;
        };
        let asker = watching.asker;
        let mut told: Vec<Told<'_>> = Vec::new();
        for (curator, which, at) in watching.curators {
            if super::watched_at(finder.as_ref(), which, at).await {
                told.push((curator, which, at));
            }
        }
        let mut known = kept.placed.remove(&asker.id).unwrap_or_default();
        let answered = placed::remember(ctx, (&asker, finder.as_ref()), &told, &mut known).await;
        let mut before = kept.libraries.remove(&asker.id).unwrap_or_default();
        for (curator, which, _) in told {
            let Some(settle) = settling else {
                continue;
            };
            let Some(holds) = holding(ctx, fillers, curator, which).await else {
                continue;
            };
            let before = before.remove(&curator.id).unwrap_or_default();
            let (mut library, due) = settled(&before, holds, now, settle);
            placed::pruned(&mut known, &curator.id, &library, answered.as_ref());
            let dropping = Dropping {
                ctx,
                finder: finder.as_ref(),
                asker,
                curator,
                which,
            };
            said.extend(dropping.forgotten(due, &mut library, &mut known).await);
            libraries.push((asker.id.clone(), curator.id.clone(), library));
        }
        remembered.push((asker.id.clone(), known));
    }
    handing::update(ctx, move |kept| {
        kept.placements_read = Some(now);
        if settling.is_some() {
            kept.libraries_read = Some(now);
        }
        for (finder, known) in remembered {
            kept.placed.insert(finder, known);
        }
        for (finder, curator, library) in libraries {
            kept.libraries
                .entry(finder)
                .or_default()
                .insert(curator, library);
        }
    })
    .await;
    said
}

/// Each item `curator`, filing `which`, holds, with its catalogue reference where it has
/// one: nothing where its library cannot be read, or where it answers no item at all.
async fn holding(
    ctx: &Ctx,
    fillers: &Fillers,
    curator: &Filler,
    which: Kind,
) -> Option<BTreeMap<CuratorId, Option<i64>>> {
    let curate = super::super::curating::curated(ctx, fillers, curator).await?;
    let holds: BTreeMap<CuratorId, Option<i64>> = curate
        .library(which.into())
        .await
        .ok()?
        .into_iter()
        .map(|item| (item.id, item.reference))
        .collect();
    (!holds.is_empty()).then_some(holds)
}

/// The removal of what one finder placed for the items one curator dropped.
struct Dropping<'a> {
    ctx: &'a Ctx,
    finder: &'a dyn fetch::Fills,
    asker: Cleared<'a>,
    curator: &'a Filler,
    which: Kind,
}

impl Dropping<'_> {
    /// Remove the subtitles of each item of `due`, and say what came of each.
    ///
    /// An item `library` holds under another id is left as it is, what is `known` of it
    /// going over to that id. Of any other the finder is asked to forget it, and each file
    /// `known` of it that still stands as it was placed is then removed. Where its curator
    /// answered no catalogue reference for it, whether it is held again cannot be told and
    /// only the finder is asked. What failed is kept, so the next read does it again.
    async fn forgotten(
        &self,
        due: Vec<CuratorId>,
        library: &mut Library,
        known: &mut Known,
    ) -> Vec<String> {
        let mut said = Vec::new();
        let mut forgets = true;
        for id in due.into_iter().filter(|id| super::takes(self.asker, id)) {
            if let Some(again) = library.held_again(&id) {
                placed::handed_over(known, &self.curator.id, &id, &again);
                library.missed.remove(&id);
                continue;
            }
            let mine = placed::taken_out(known, &self.curator.id, &id);
            let mine = if library.references.contains_key(&id) {
                mine
            } else {
                Known::new()
            };
            let before = placed::seen(self.ctx, &self.asker, mine, false).await;
            let forgot = if forgets {
                self.forget(&id).await
            } else {
                None
            };
            forgets = forgot.is_some();
            let after = placed::seen(self.ctx, &self.asker, before.standing.clone(), true).await;
            said.extend(self.said(&id, &before, &after, forgot.as_ref()));
            if matches!(forgot, Some(Ok(()))) && before.failed.is_empty() && after.failed.is_empty()
            {
                library.missed.remove(&id);
            }
            for (file, (one, _)) in before.failed.into_iter().chain(after.failed) {
                known.insert(file, one);
            }
        }
        said
    }

    /// What asking the finder to forget the item `id` came to: nothing where it cannot
    /// forget one.
    async fn forget(&self, id: &CuratorId) -> Option<Result<(), Failure>> {
        let item = SubtitledItem {
            which: self.which,
            id: id.clone(),
            episode: None,
        };
        match self.finder.forget(item).await {
            Err(Failure::Unsupported { .. }) => None,
            forgot => Some(forgot),
        }
    }

    /// What came of removing the subtitles of the item `id`, a sentence each: what stood
    /// `before` the finder was asked and is gone `after`, what was changed and stays, what
    /// could not be removed, and what the finder answered where it failed or where nothing
    /// was known to look for.
    fn said(
        &self,
        id: &CuratorId,
        before: &Seen,
        after: &Seen,
        forgot: Option<&Result<(), Failure>>,
    ) -> Vec<String> {
        let (finder, curator) = (&self.asker.name, &self.curator.name);
        let gone = format!("item {id}, which {curator} no longer holds");
        let changed = before.changed + after.changed;
        let mut said = Vec::new();
        if after.gone > 0 {
            said.push(format!(
                "removed {} subtitle{} {finder} placed for {gone}",
                after.gone,
                s(after.gone)
            ));
        }
        if changed > 0 {
            said.push(format!(
                "left {changed} subtitle{} {finder} placed for {gone}: changed since",
                s(changed)
            ));
        }
        let mut failed = before.failed.values().chain(after.failed.values());
        if let Some((_, why)) = failed.next() {
            let files = failed.count() + 1;
            said.push(format!(
                "could not remove {files} subtitle{} {finder} placed for {gone}, and tries \
                 again at the next read: {why}",
                s(files)
            ));
        }
        match forgot {
            Some(Err(failure)) => said.push(format!(
                "{finder} could not be asked to remove the subtitles of {gone}, and is asked \
                 again at the next read: {failure}"
            )),
            Some(Ok(())) if said.is_empty() => said.push(format!(
                "{finder} was asked to remove the subtitles of {gone}, and does not say which \
                 it removed"
            )),
            Some(Ok(())) | None => {}
        }
        said
    }
}

#[cfg(test)]
mod tests;
