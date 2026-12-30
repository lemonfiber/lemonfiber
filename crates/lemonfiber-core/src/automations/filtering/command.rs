//! What a caller asks of a filter, and what doing it came to.

use super::store::{self, Filters};
use super::{checking, DraftedFilter, DraftedLimit, Holds, Named};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::AnnounceFiltered;
use crate::ports::service::{AnnounceRule, AnnounceWants};

/// Which filter a caller means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    /// The one with this id.
    Id(String),
    /// The one with this name.
    Name(String),
}

/// A condition of a filter, as one is taken away by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// The words its name holds.
    Words,
    /// The words its name does not hold.
    Without,
    /// The titles.
    Titles,
    /// The years.
    Years,
    /// The resolutions.
    Resolutions,
    /// The sources.
    Sources,
    /// The codecs.
    Codecs,
    /// The release groups.
    Groups,
    /// The release groups it is not from.
    WithoutGroups,
    /// The fewest bytes.
    Smallest,
    /// The most bytes.
    Largest,
    /// The categories.
    Categories,
    /// Freeleech alone.
    Freeleech,
}

impl Condition {
    /// Take this condition out of `wants`.
    fn cleared(self, wants: &mut AnnounceWants) {
        match self {
            Self::Words => wants.words.clear(),
            Self::Without => wants.without.clear(),
            Self::Titles => wants.titles.clear(),
            Self::Years => wants.years.clear(),
            Self::Resolutions => wants.resolutions.clear(),
            Self::Sources => wants.sources.clear(),
            Self::Codecs => wants.codecs.clear(),
            Self::Groups => wants.groups.clear(),
            Self::WithoutGroups => wants.without_groups.clear(),
            Self::Smallest => wants.smallest = None,
            Self::Largest => wants.largest = None,
            Self::Categories => wants.categories.clear(),
            Self::Freeleech => wants.freeleech = false,
        }
    }
}

/// What to change of what a filter wants, each part left as it is where it is not given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanting {
    /// The conditions to take away, before any is given.
    pub cleared: Vec<Condition>,
    /// Words its name holds.
    pub words: Option<Vec<String>>,
    /// Words its name does not hold.
    pub without: Option<Vec<String>>,
    /// Titles.
    pub titles: Option<Vec<String>>,
    /// Years.
    pub years: Option<Vec<u16>>,
    /// Resolutions.
    pub resolutions: Option<Vec<String>>,
    /// Sources.
    pub sources: Option<Vec<String>>,
    /// Codecs.
    pub codecs: Option<Vec<String>>,
    /// Release groups.
    pub groups: Option<Vec<String>>,
    /// Release groups it is not from.
    pub without_groups: Option<Vec<String>>,
    /// The fewest bytes it holds.
    pub smallest: Option<u64>,
    /// The most bytes it holds.
    pub largest: Option<u64>,
    /// Categories.
    pub categories: Option<Vec<String>>,
    /// Whether it is taken only where it is freeleech.
    pub freeleech: Option<bool>,
}

impl Wanting {
    /// `wants` with every part this gives in place of its own.
    #[must_use]
    pub fn made_to(self, mut wants: AnnounceWants) -> AnnounceWants {
        for condition in &self.cleared {
            condition.cleared(&mut wants);
        }
        AnnounceWants {
            words: self.words.unwrap_or(wants.words),
            without: self.without.unwrap_or(wants.without),
            titles: self.titles.unwrap_or(wants.titles),
            years: self.years.unwrap_or(wants.years),
            resolutions: self.resolutions.unwrap_or(wants.resolutions),
            sources: self.sources.unwrap_or(wants.sources),
            codecs: self.codecs.unwrap_or(wants.codecs),
            groups: self.groups.unwrap_or(wants.groups),
            without_groups: self.without_groups.unwrap_or(wants.without_groups),
            smallest: self.smallest.or(wants.smallest),
            largest: self.largest.or(wants.largest),
            categories: self.categories.unwrap_or(wants.categories),
            freeleech: self.freeleech.unwrap_or(wants.freeleech),
        }
    }
}

/// What to change of a filter, each part left as it is where it is not given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterChange {
    /// Its name.
    pub name: Option<String>,
    /// Each tracker it is held against.
    pub trackers: Option<Vec<String>>,
    /// The one destination it delivers to.
    pub destination: Option<String>,
    /// The most it grabs inside a window.
    pub limit: Option<DraftedLimit>,
    /// What it wants of a release.
    pub wants: Wanting,
    /// The order it is asked in.
    pub priority: Option<i32>,
}

impl FilterChange {
    /// `drafted` with every part this gives in place of its own.
    fn made_to(self, drafted: DraftedFilter) -> DraftedFilter {
        DraftedFilter {
            name: self.name.unwrap_or(drafted.name),
            enabled: drafted.enabled,
            trackers: self.trackers.unwrap_or(drafted.trackers),
            destination: self.destination.unwrap_or(drafted.destination),
            limit: self.limit.or(drafted.limit),
            wants: self.wants.made_to(drafted.wants),
            priority: self.priority.unwrap_or(drafted.priority),
        }
    }
}

/// What is asked of a filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterAction {
    /// Keep it as it is given, in place of one where one is named.
    Save {
        /// The filter, whole.
        drafted: Box<DraftedFilter>,
        /// The one it replaces, by its id and the revision it was read at.
        replaces: Option<(String, String)>,
        /// Whether making a copy of one made in the watcher's own screen, and switching that
        /// one off, was agreed to.
        confirm: bool,
    },
    /// Change the parts given of one as it stands.
    Amend {
        /// The filter, by its name.
        name: String,
        /// What to change.
        change: Box<FilterChange>,
        /// As on a save.
        confirm: bool,
    },
    /// Switch it on or off.
    Switch {
        /// The filter.
        which: Which,
        /// The revision it was read at, or none for it as it stands.
        revision: Option<String>,
        /// Whether it is to be on.
        enabled: bool,
    },
    /// Remove it, where that was agreed to.
    Remove {
        /// The filter.
        which: Which,
        /// The revision it was read at, or none for it as it stands.
        revision: Option<String>,
        /// Whether the removal was agreed to.
        confirm: bool,
    },
}

/// Do what `action` asks, checked against what the watcher `holds`.
///
/// # Errors
///
/// Where the filter is refused, is not there, changed since it was read, or cannot be kept
/// or journalled.
pub(crate) fn commanded(
    ctx: &Ctx,
    action: FilterAction,
    holds: Option<&Holds>,
) -> Result<AnnounceFiltered, Box<Problem>> {
    match action {
        FilterAction::Save {
            drafted,
            replaces,
            confirm,
        } => {
            let named = replaces.map(|(id, revision)| Named {
                id,
                revision: Some(revision),
            });
            saved(ctx, &drafted, named.as_ref(), holds, confirm)
        }
        FilterAction::Amend {
            name,
            change,
            confirm,
        } => {
            let (named, drafted) = standing(&store::kept(ctx)?, holds, &Which::Name(name))?;
            saved(ctx, &change.made_to(drafted), Some(&named), holds, confirm)
        }
        FilterAction::Switch {
            which,
            revision,
            enabled,
        } => {
            let (named, drafted) = read_as(ctx, holds, &which, revision)?;
            let (revision, original) = super::switched(ctx, &named, enabled, holds)?;
            Ok(AnnounceFiltered::Kept {
                revision,
                takes_everything: drafted.wants.takes_everything(),
                original,
                id: named.id,
                handed_over: false,
                why: None,
            })
        }
        FilterAction::Remove {
            which,
            revision,
            confirm,
        } => {
            let (named, drafted) = read_as(ctx, holds, &which, revision)?;
            super::removed(ctx, &named, holds, ctx.dry_run || !confirm)?;
            let (id, name) = (named.id, drafted.name);
            Ok(if confirm {
                AnnounceFiltered::Removed {
                    id,
                    name,
                    handed_over: false,
                    why: None,
                }
            } else {
                AnnounceFiltered::Unconfirmed { id, name }
            })
        }
    }
}

/// Keep `drafted` in place of `replaced`, and say what that came to: where it would take
/// over a filter made in the watcher's own screen and that was not agreed to, what it would
/// do, keeping nothing.
fn saved(
    ctx: &Ctx,
    drafted: &DraftedFilter,
    replaced: Option<&Named>,
    holds: Option<&Holds>,
    confirm: bool,
) -> Result<AnnounceFiltered, Box<Problem>> {
    let takes_over = replaced.zip(holds).is_some_and(|(named, holds)| {
        let mut seen = holds.filters.iter();
        seen.any(|seen| !seen.ours && seen.id == named.id)
    });
    let unagreed = takes_over && !confirm;
    let saved = super::saved(ctx, drafted, replaced, holds, ctx.dry_run || unagreed)?;
    let takes_everything = saved.rule.wants.takes_everything();
    Ok(match saved.rule.original {
        Some(original) if unagreed => AnnounceFiltered::TakesOver {
            original,
            left_behind: saved.left_behind,
            takes_everything,
        },
        original => AnnounceFiltered::Kept {
            id: saved.rule.id,
            revision: saved.revision,
            takes_everything,
            original,
            handed_over: false,
            why: None,
        },
    })
}

/// The filter `which` names, read at `revision` where one is given.
fn read_as(
    ctx: &Ctx,
    holds: Option<&Holds>,
    which: &Which,
    revision: Option<String>,
) -> Result<(Named, DraftedFilter), Box<Problem>> {
    let kept = store::kept(ctx)?;
    let (named, drafted) = standing(&kept, holds, which)?;
    Ok((Named { revision, ..named }, drafted))
}

/// The filter `which` names as it stands, among those `kept` and those the watcher `holds`
/// that lemonfiber did not make; refused where its name is more than one of either.
fn standing(
    kept: &Filters,
    holds: Option<&Holds>,
    which: &Which,
) -> Result<(Named, DraftedFilter), Box<Problem>> {
    let is = |id: &str, name: &str| match which {
        Which::Id(wanted) => wanted == id,
        Which::Name(wanted) => checking::same(wanted, name),
    };
    let ours = kept
        .iter()
        .filter(|one| is(&one.rule.id, &one.rule.name))
        .map(|one| (&one.rule.id, &one.revision, drafted_of(&one.rule)));
    if let Some(found) = only(ours)? {
        return Ok(found);
    }
    let theirs = holds
        .ok_or_else(checking::unasked)?
        .filters
        .iter()
        .filter(|seen| !seen.ours && is(&seen.id, &seen.drafted.name))
        .map(|seen| (&seen.id, &seen.revision, seen.drafted.clone()));
    only(theirs)?.ok_or_else(checking::gone)
}

/// The one of `found`, or none where there is none.
///
/// # Errors
///
/// Where there is more than one.
fn only<'a>(
    mut found: impl Iterator<Item = (&'a String, &'a String, DraftedFilter)>,
) -> Result<Option<(Named, DraftedFilter)>, Box<Problem>> {
    let Some((id, revision, drafted)) = found.next() else {
        return Ok(None);
    };
    if found.next().is_some() {
        return Err(checking::ambiguous(&drafted.name));
    }
    let named = Named {
        id: id.clone(),
        revision: Some(revision.clone()),
    };
    Ok(Some((named, drafted)))
}

/// `rule` as it would be given.
pub(super) fn drafted_of(rule: &AnnounceRule) -> DraftedFilter {
    DraftedFilter {
        name: rule.name.clone(),
        enabled: rule.enabled,
        trackers: rule.trackers.clone(),
        destination: rule.destination.clone(),
        limit: Some(DraftedLimit {
            grabs: rule.cap.grabs.into(),
            per: checking::per_word(rule.cap.per),
        }),
        wants: rule.wants.clone(),
        priority: rule.priority,
    }
}
