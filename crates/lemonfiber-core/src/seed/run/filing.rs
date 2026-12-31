//! Where each download client files each category's completed downloads.
//!
//! Every category a curator hands a client is filed under the one completed folder both
//! clients share, `/data/downloads/complete/<category>`, so a curator's downloads land in
//! one folder whichever client fetched them. Each client is told over `download.usenet`
//! or `download.torrent`, through this build's adapter for an assembled client and over
//! its contract for a plugin's, and read back.
//!
//! **A folder the operator chose is theirs.** One a client holds for a category, other
//! than the one lemonfiber last filed there, is kept and said as drift. Where lemonfiber
//! has filed nothing there yet, what the client holds is its own default rather than a
//! choice anybody made, so the category is filed.
//!
//! **A client with one folder for everything keeps the one it has**, where that is beneath the
//! data location: each category lands beneath it, which is filed right. One outside is
//! refused with nothing written.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use super::baseline::DATA_ROOT;
use super::clients::category_for;
use super::connecting::{pairings, Connection};
use super::curating::curators;
use super::Ctx;
use crate::baseline::Baseline;
use crate::ports::service::Filed;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// The folder each category's own completed folder is beneath, and where a client set up
/// anew puts a download without one.
pub(super) fn complete() -> String {
    format!("{DATA_ROOT}/downloads/complete")
}

/// The folder a category's completed downloads land in, whichever client fetched them.
#[must_use]
pub(crate) fn completed(category: &str) -> String {
    format!("{}/{category}", complete())
}

/// Whether `one` lands where it belongs: in its category's own folder, or beneath the one
/// folder its client keeps everything in.
pub(crate) fn lands_right(one: &Filed) -> bool {
    one.folder == completed(&one.category) || keeps_its_own(one)
}

/// Whether `one` lands beneath the one folder its client keeps everything in, and that is
/// beneath the data location.
fn keeps_its_own(one: &Filed) -> bool {
    one.one_folder
        .as_deref()
        .is_some_and(|kept| is_beneath(kept, DATA_ROOT) && is_beneath(&one.folder, kept))
}

/// Whether `path` is a folder beneath `root`, stepping back nowhere on its way.
pub(super) fn is_beneath(path: &str, root: &str) -> bool {
    Path::new(path).strip_prefix(root).is_ok_and(|rest| {
        rest.components().next().is_some()
            && rest
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
    })
}

/// Why nothing is filed on a client that answers `held`: it keeps everything in one folder,
/// outside the data location.
fn outside(held: &BTreeMap<String, Filed>) -> Option<State> {
    let kept = held
        .values()
        .filter_map(|one| one.one_folder.as_deref())
        .find(|kept| !is_beneath(kept, DATA_ROOT))?;
    Some(State::Failed {
        detail: format!(
            "it keeps every download beneath {kept}, outside {DATA_ROOT}, where nothing is \
             imported from. Nothing was changed. Choose a folder beneath {DATA_ROOT} in the \
             client, then run lemonfiber seed again"
        ),
    })
}

/// Where each category lands on every download client that keeps everything in one folder of
/// the operator's, by the id the client is asked under and the category.
#[derive(Default)]
pub(super) struct Kept(pub(super) BTreeMap<(String, String), String>);

impl Kept {
    /// What the download clients answer now, where a curator is handed the folder its
    /// downloads complete into. A client that does not answer keeps nothing of its own.
    pub(super) async fn read(ctx: &Ctx, fillers: &Fillers) -> Self {
        let mut kept = Self::default();
        if !curators(fillers)
            .iter()
            .any(|curator| curator.takes_completed())
        {
            return kept;
        }
        for target in crate::app::targets::download_targets(ctx, fillers).await {
            let client = target.client();
            let held = client.filing().filed().await.unwrap_or_default();
            for one in held.into_iter().filter(keeps_its_own) {
                kept.0
                    .insert((target.service.clone(), one.category), one.folder);
            }
        }
        kept
    }

    /// The folder `category` completes into on the client asked under `id`.
    pub(super) fn folder(&self, id: &str, category: &str) -> String {
        self.0
            .get(&(id.to_owned(), category.to_owned()))
            .cloned()
            .unwrap_or_else(|| completed(category))
    }
}

/// The field of the baseline a category's completed folder is recorded under.
fn field(category: &str) -> String {
    format!("completed:{category}")
}

/// Every download client a curator hands downloads to, by the id it is asked under — the
/// adapter in front of it, where one is — with the categories it is handed them under.
fn categories(fillers: &Fillers) -> BTreeMap<String, BTreeSet<String>> {
    let mut wanted: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for pairing in pairings(fillers) {
        let Ok((Connection::DownloadClient(_), _, _)) = &pairing.made else {
            continue;
        };
        let Some(category) = pairing
            .asker
            .media_types
            .first()
            .and_then(|media| category_for(media))
        else {
            continue;
        };
        let asked = fillers.fronting(pairing.filler).unwrap_or(pairing.filler);
        wanted
            .entry(asked.id.clone())
            .or_default()
            .insert(category.value);
    }
    wanted
}

/// Every folder a category's completed downloads land in, as the clients read it back.
pub(super) type Completed = BTreeMap<String, BTreeSet<String>>;

/// Tell every download client a curator hands downloads to where each of its categories
/// completes, and say how each stands, with every folder each category completes into
/// as the clients read it back.
pub(super) async fn seed_completed_folders(
    ctx: &Ctx,
    fillers: &Fillers,
    baseline: &mut Baseline,
) -> (Vec<Wiring>, Completed) {
    let wanted = categories(fillers);
    let mut wirings = Vec::new();
    let mut held = Completed::new();
    for target in crate::app::targets::download_targets(ctx, fillers).await {
        let Some(categories) = wanted.get(&target.service) else {
            continue;
        };
        let name = fillers
            .service(&target.service)
            .map(|filler| fillers.fronted_by(filler).unwrap_or(filler))
            .map_or(target.service.as_str(), |filler| filler.name.as_str());
        let client = target.client();
        let (state, now) = filed(ctx, client.filing(), &target.service, categories, baseline).await;
        for category in categories {
            if let Some(folder) = now.get(category) {
                held.entry(category.clone())
                    .or_default()
                    .insert(folder.clone());
            }
        }
        wirings.push(Wiring::settled(format!("{name} completed folders"), state));
    }
    (wirings, held)
}

/// What became of filing `categories` on one client recorded under `id`, and what it
/// files each category under afterwards, as it reads it back.
async fn filed(
    ctx: &Ctx,
    client: &dyn crate::ports::service::Filing,
    id: &str,
    categories: &BTreeSet<String>,
    baseline: &mut Baseline,
) -> (State, BTreeMap<String, String>) {
    let held = match client.filed().await {
        Ok(held) => by_category(held),
        Err(failure) => return (crate::seed::unreached(&failure), BTreeMap::new()),
    };
    if let Some(refused) = outside(&held) {
        return (refused, BTreeMap::new());
    }
    let mut owed = Vec::new();
    let mut drifted = false;
    for category in categories {
        let holds = held.get(category);
        if holds.is_some_and(lands_right) {
            continue;
        }
        let holds = holds.map(|one| one.folder.as_str());
        match baseline.expected(id, &field(category)) {
            Some(last) if holds.is_some() && holds != Some(last) => drifted = true,
            _ => owed.push(Filed::landing(category, completed(category))),
        }
    }
    if owed.is_empty() {
        record(ctx, baseline, id, categories, &held);
        let state = if drifted {
            State::Drifted
        } else {
            State::AlreadyWired
        };
        return (state, folders(held));
    }
    if ctx.dry_run {
        let state = State::WouldWire {
            yours: Some(described(owed.iter().map(|one| {
                (one.category.as_str(), folder_in(&held, &one.category))
            }))),
            ours: Some(described(
                owed.iter()
                    .map(|one| (one.category.as_str(), one.folder.as_str())),
            )),
        };
        return (state, folders(held));
    }
    if let Err(failure) = client.file_under(&owed).await {
        let state = State::Failed {
            detail: format!("the completed folders could not be set: {failure}"),
        };
        return (state, folders(held));
    }
    let now = match client.filed().await {
        Ok(now) => by_category(now),
        Err(failure) => {
            let state = State::Failed {
                detail: format!("the completed folders could not be read back: {failure}"),
            };
            return (state, BTreeMap::new());
        }
    };
    record(ctx, baseline, id, categories, &now);
    let state = match owed
        .iter()
        .find(|one| !now.get(&one.category).is_some_and(lands_right))
    {
        Some(missed) => State::Failed {
            detail: format!(
                "{} was set to complete into {} and the client files it under {}",
                missed.category,
                missed.folder,
                folder_in(&now, &missed.category)
            ),
        },
        None if drifted => State::Drifted,
        None => State::Wired,
    };
    (state, folders(now))
}

/// Record every category the client now files where lemonfiber files it.
fn record(
    ctx: &Ctx,
    baseline: &mut Baseline,
    id: &str,
    categories: &BTreeSet<String>,
    held: &BTreeMap<String, Filed>,
) {
    let at = ctx.stamp();
    for category in categories {
        let wanted = completed(category);
        if held.get(category).is_some_and(|one| one.folder == wanted) {
            baseline.record(id, &field(category), &wanted, at);
        }
    }
}

/// What a client files, by category.
fn by_category(filed: Vec<Filed>) -> BTreeMap<String, Filed> {
    filed
        .into_iter()
        .map(|one| (one.category.clone(), one))
        .collect()
}

/// The folder each category of `held` lands in.
fn folders(held: BTreeMap<String, Filed>) -> BTreeMap<String, String> {
    held.into_iter()
        .map(|(category, one)| (category, one.folder))
        .collect()
}

/// The folder `category` lands in, as `held` says, in words.
fn folder_in<'a>(held: &'a BTreeMap<String, Filed>, category: &str) -> &'a str {
    held.get(category)
        .map_or("nothing", |one| one.folder.as_str())
}

/// Each category and its folder, as one line of a report.
fn described<'a>(folders: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    folders
        .map(|(category, folder)| format!("{category} under {folder}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests;
