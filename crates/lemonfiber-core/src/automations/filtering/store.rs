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
use crate::ports::service::{AnnounceOriginal, AnnounceRule, FilterSettled, SettledFilter};

/// One filter as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KeptRule {
    /// The filter.
    pub(crate) rule: AnnounceRule,
    /// What it is named as it stands now by, another after every change.
    pub(crate) revision: String,
    /// The revision the watcher last answered it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handed: Option<String>,
    /// Why the watcher does not hold it, in its words, where it said why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) refused: Option<String>,
    /// When it was last put back in the watcher after somebody changed or removed it there, in whole
    /// Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) put_back: Option<u64>,
    /// Whether the filter it was made from is off, where it was made from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) original: Option<SwitchedOff>,
}

/// Whether the filter a kept one was made from is off, so that the kept one may work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SwitchedOff {
    /// It is to be switched off, as the operator agreed to on taking it over.
    Owed,
    /// It has to read off before the kept one works, and is not switched: an undo brought the
    /// kept one back.
    Awaited,
    /// The watcher answered that it is off or gone.
    Done,
}

impl KeptRule {
    /// Whether the watcher answered that it holds this filter as it is kept now.
    pub(crate) fn handed_over(&self) -> bool {
        self.handed.as_ref() == Some(&self.revision)
    }

    /// Whether it may work: it was made from no filter, or that one is off.
    pub(crate) fn may_work(&self) -> bool {
        self.original
            .is_none_or(|original| original == SwitchedOff::Done)
    }
}

/// A filter no longer kept that the watcher may still hold, or whose original is still to be
/// switched on again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Leaving {
    /// The id it was kept as.
    pub(crate) id: String,
    /// Its name.
    pub(crate) name: String,
    /// Whether the watcher answered that it is gone.
    #[serde(default)]
    pub(crate) gone: bool,
    /// The filter it was made from, where undoing the take-over switches that on again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) back: Option<AnnounceOriginal>,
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
    /// Each filter no longer kept with something still to do in the watcher.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leaving: Vec<Leaving>,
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

    /// Each filter no longer kept with something still to do in the watcher.
    pub(crate) fn leaving(&self) -> &[Leaving] {
        &self.leaving
    }

    /// Whether the watcher is to be handed anything.
    pub(crate) fn concern_the_watcher(&self) -> bool {
        !self.kept.is_empty() || !self.leaving.is_empty()
    }

    /// Whether the filter the watcher holds as `original` was on before it was taken over, as
    /// an undone take-over that did not switch it on again yet knows it.
    pub(super) fn to_be_on_again(&self, original: &str) -> bool {
        self.leaving
            .iter()
            .filter_map(|one| one.back.as_ref())
            .any(|back| back.id == original && back.was_on)
    }

    /// Switch off the filter `id` was made from before `id` works.
    pub(super) fn takes_over(&mut self, id: &str) {
        self.originally(id, SwitchedOff::Owed);
    }

    /// Whether the filter `id` was made from is off is `original` from now on.
    pub(super) fn originally(&mut self, id: &str, original: SwitchedOff) {
        if let Some(kept) = self.kept.iter_mut().find(|kept| kept.rule.id == id) {
            kept.original = Some(original);
        }
    }

    /// Switch `original` on again once the filter `id`, made from it, is gone.
    pub(super) fn gives_back(&mut self, id: &str, original: &AnnounceOriginal) {
        if let Some(one) = self.leaving.iter_mut().find(|one| one.id == id) {
            one.back = Some(original.clone());
        }
    }

    /// The filter `id` was made from is on again, or is not there any more.
    pub(super) fn given_back(&mut self, id: &str) {
        self.leaving.retain(|one| one.id != id);
    }

    /// Note what `settled` says became of each filter `given` was handed as, `now`; a filter
    /// changed since is not handed over by it.
    pub(super) fn answered(&mut self, given: &Self, settled: &[SettledFilter], now: u64) {
        let came_to = |id: &str| {
            let one = settled.iter().find(|one| one.id == id);
            one.map(|one| &one.came_to)
        };
        for kept in &mut self.kept {
            let Some(was) = given.find(&kept.rule.id).filter(|was| was.may_work()) else {
                continue;
            };
            let (handed, refused) = match came_to(&kept.rule.id) {
                Some(FilterSettled::Refused { why }) => (None, Some(why.clone())),
                Some(FilterSettled::Removed) | None => {
                    let why = "it did not say what became of this filter";
                    (None, Some(why.to_owned()))
                }
                Some(FilterSettled::Unchanged) => (Some(was.revision.clone()), None),
                Some(FilterSettled::Made | FilterSettled::PutBack) => {
                    if was.handed_over() {
                        kept.put_back = Some(now);
                    }
                    (Some(was.revision.clone()), None)
                }
            };
            kept.handed = handed;
            kept.refused = refused;
        }
        for one in &mut self.leaving {
            let was_leaving = given.leaving.iter().any(|was| was.id == one.id);
            let held = matches!(came_to(&one.id), Some(FilterSettled::Refused { .. }));
            one.gone |= was_leaving && !held;
        }
        self.leaving.retain(|one| {
            let back = one.back.as_ref().is_some_and(|back| back.was_on);
            !one.gone || back
        });
    }

    /// Keep `current` as the filter `id`, or forget it where there is none, answering what
    /// was kept before and the revision it is at now. A filter kept as it was keeps its
    /// revision. One forgotten is still to leave the watcher; one kept again is not, and
    /// waits for the filter it was made from to be off.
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
            (None, Some(rule)) => {
                self.leaving.retain(|one| one.id != id);
                let original = rule.original.as_ref().map(|original| original.id.as_str());
                for one in &mut self.leaving {
                    if one.back.as_ref().map(|back| back.id.as_str()) == original {
                        one.back = None;
                    }
                }
                self.kept.push(KeptRule {
                    original: original.map(|_| SwitchedOff::Awaited),
                    rule,
                    revision: revision.clone(),
                    handed: None,
                    refused: None,
                    put_back: None,
                });
            }
            (_, None) => {
                self.kept.retain(|kept| kept.rule.id != id);
                self.leaving.extend(previous.iter().map(|rule| Leaving {
                    id: id.to_owned(),
                    name: rule.name.clone(),
                    gone: false,
                    back: None,
                }));
            }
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

/// Note `change` in the filters kept: what the watcher answered of them, which no journal
/// holds. A record that cannot be read or written is left, and what it says is still to be
/// done is done again.
pub(super) fn noted(ctx: &Ctx, change: impl FnOnce(&mut Filters)) {
    let _ = renoted(ctx, change);
}

/// [`noted`], or none where the record cannot be read or written.
fn renoted(ctx: &Ctx, change: impl FnOnce(&mut Filters)) -> Option<()> {
    let at = crate::app::targets::beside_env(ctx, ANNOUNCE_FILTERS)?;
    let _hold = held(&at).ok()?;
    let mut filters: Filters = crate::app::record::read(Some(&at)).ok()?;
    change(&mut filters);
    crate::app::record::keep(Some(&at), &filters).ok()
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
