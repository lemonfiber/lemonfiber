//! The filters kept, each whole, with the revision a caller names it as it read it by, and
//! the journal entry a change still owes.
//!
//! A change and the entry it owes are written as one, and the entry is let go only once the
//! journal holds it. A run that ends between the two leaves the entry owed, and whatever
//! touches the filters next writes it first.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::app::recover::{journal_at, journalled};
use crate::app::Ctx;
use crate::config::held::Hold;
use crate::config::paths::ANNOUNCE_FILTERS;
use crate::config::store::Failure;
use crate::error::{Diagnose as _, Problem};
use crate::journal::Change;
use crate::ports::service::AnnounceRule;

/// One filter as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KeptRule {
    /// The filter.
    pub(crate) rule: AnnounceRule,
    /// What it is named as it stands now by, another after every change.
    pub(crate) revision: String,
    /// When it was last put back in the watcher, in whole Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) put_back: Option<u64>,
}

/// Every filter kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Filters {
    /// The revision the last change left, which the next is made from.
    #[serde(default)]
    latest: String,
    /// Each filter, in the order it was made.
    #[serde(default)]
    kept: Vec<KeptRule>,
    /// The entries of the last change, where the journal is not known to hold them yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    owed: Vec<Change>,
}

impl Filters {
    /// Each filter kept.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &KeptRule> {
        self.kept.iter()
    }

    /// The filter kept as `id`.
    pub(crate) fn find(&self, id: &str) -> Option<&KeptRule> {
        self.kept.iter().find(|kept| kept.rule.id == id)
    }

    /// The revision a change of the filter `id` to `current` leaves: a digest of it and of
    /// every change before it, so one revision never names two different states, and a
    /// restored record does not give one out again for something else.
    fn next(&mut self, id: &str, current: Option<&AnnounceRule>) -> String {
        let made = serde_json::to_string(&(&self.latest, id, current)).unwrap_or_default();
        self.latest = crate::keys::digest(&made);
        self.latest.clone()
    }

    /// Keep `current` as the filter `id`, or forget it where there is none, answering what
    /// was kept before and the revision it is at now. A filter kept as it was keeps its
    /// revision.
    pub(super) fn settle(
        &mut self,
        id: &str,
        current: Option<AnnounceRule>,
    ) -> (Option<AnnounceRule>, Option<String>) {
        let at = self.kept.iter().position(|kept| kept.rule.id == id);
        let before = at.and_then(|at| self.kept.get(at)).cloned();
        let previous = before.as_ref().map(|kept| kept.rule.clone());
        if previous == current {
            return (previous, before.map(|kept| kept.revision));
        }
        let revision = self.next(id, current.as_ref());
        match (at.and_then(|at| self.kept.get_mut(at)), current) {
            (Some(kept), Some(rule)) => {
                kept.rule = rule;
                kept.revision.clone_from(&revision);
            }
            (None, Some(rule)) => self.kept.push(KeptRule {
                rule,
                revision: revision.clone(),
                put_back: None,
            }),
            (_, None) => self.kept.retain(|kept| kept.rule.id != id),
        }
        (previous, Some(revision))
    }

    /// Owe the journal `entries`, as a run that ended before it held them does.
    #[cfg(test)]
    pub(super) fn owe(&mut self, entries: Vec<Change>) {
        self.owed = entries;
    }

    /// Write each entry still owed to `journal`, where it does not hold it.
    fn caught_up(&mut self, journal: &Path) -> Result<(), Failure> {
        let owed = std::mem::take(&mut self.owed);
        if owed.is_empty() {
            return Ok(());
        }
        journalled(journal, &beyond(journal_at(journal)?.changes(), owed))
    }
}

/// Each entry of `owed` that `held` does not hold.
fn beyond(held: &[Change], owed: Vec<Change>) -> Vec<Change> {
    owed.into_iter()
        .filter(|owed| !held.contains(owed))
        .collect()
}

/// `changes`, as the journal holds them, and after them each change made to a filter whose
/// run ended before the journal held it; `changes` alone where the filters cannot be read.
pub(crate) fn with_owed(ctx: &Ctx, changes: &[Change]) -> Vec<Change> {
    let owed = kept(ctx).map(|kept| kept.owed).unwrap_or_default();
    let owed = beyond(changes, owed);
    changes.iter().cloned().chain(owed).collect()
}

/// Every filter kept.
///
/// # Errors
///
/// Where the record is there and cannot be read.
pub(crate) fn kept(ctx: &Ctx) -> Result<Filters, Box<Problem>> {
    crate::app::record::read(crate::app::targets::beside_env(ctx, ANNOUNCE_FILTERS).as_deref())
}

/// A change made to the filters kept, answering the journal's entries of it, or none where
/// nothing changed.
type Changing<'a> = dyn FnMut(&mut Filters) -> Result<Vec<Change>, Box<Problem>> + 'a;

/// Make `change` to the filters kept and journal what it answers, held from the reading to
/// the writing. A change the journal does not take is taken back; where that fails too, it
/// stays owed.
///
/// # Errors
///
/// Where there is nowhere to keep them or their journal, they cannot be held, read, written
/// or journalled, or `change` refuses.
pub(super) fn amended(ctx: &Ctx, change: &mut Changing) -> Result<(), Box<Problem>> {
    let (at, journal) = crate::app::targets::beside_env(ctx, ANNOUNCE_FILTERS)
        .zip(crate::app::targets::layout(ctx).map(|paths| paths.journal()))
        .ok_or_else(|| Box::new(Failure::Nowhere.problem()))?;
    let _hold = held(&at).map_err(|failure| Box::new(failure.problem()))?;
    let mut filters: Filters = crate::app::record::read(Some(&at))?;
    filters
        .caught_up(&journal)
        .map_err(|failure| Box::new(failure.problem()))?;
    let before = filters.clone();
    let made = change(&mut filters)?;
    if made.is_empty() {
        return Ok(());
    }
    filters.owed.clone_from(&made);
    crate::app::record::keep(Some(&at), &filters)?;
    if let Err(failure) = journalled(&journal, &made) {
        let _ = crate::app::record::keep(Some(&at), &before);
        return Err(Box::new(failure.problem()));
    }
    filters.owed.clear();
    let _ = crate::app::record::keep(Some(&at), &filters);
    Ok(())
}

/// The record at `at`, held against every other change of it.
fn held(at: &Path) -> Result<Hold, Failure> {
    Hold::taken(at).map_err(|why| Failure::NotWritten {
        path: at.to_path_buf(),
        reason: why.to_string(),
    })
}

/// Keep `rule` as it is given, owing the journal nothing.
#[cfg(test)]
pub(crate) fn kept_as(ctx: &Ctx, rule: &AnnounceRule) {
    let at = crate::app::targets::beside_env(ctx, ANNOUNCE_FILTERS);
    let mut filters: Filters = crate::app::record::kept(at.as_deref());
    filters.settle(&rule.id, Some(rule.clone()));
    assert!(crate::app::record::keep(at.as_deref(), &filters).is_ok());
}
