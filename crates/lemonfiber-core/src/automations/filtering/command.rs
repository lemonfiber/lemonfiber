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

/// What to change of what a filter wants, each part left as it is where it is not given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanting {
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
    pub fn made_to(self, wants: AnnounceWants) -> AnnounceWants {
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
    },
    /// Change the parts given of one as it stands.
    Amend {
        /// The filter, by its name.
        name: String,
        /// What to change.
        change: Box<FilterChange>,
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
        FilterAction::Save { drafted, replaces } => {
            let named = replaces.map(|(id, revision)| Named {
                id,
                revision: Some(revision),
            });
            saved(ctx, &drafted, named.as_ref(), holds)
        }
        FilterAction::Amend { name, change } => {
            let kept = store::kept(ctx)?;
            let (named, drafted) = standing(&kept, holds, &Which::Name(name))?;
            saved(ctx, &change.made_to(drafted), Some(&named), holds)
        }
        FilterAction::Switch {
            which,
            revision,
            enabled,
        } => {
            let (named, drafted) = read_as(ctx, holds, &which, revision)?;
            super::switched(ctx, &named, enabled, holds)?;
            Ok(AnnounceFiltered::Kept {
                revision: revision_of(ctx, &named.id)?,
                id: named.id,
                takes_everything: drafted.wants.takes_everything(),
            })
        }
        FilterAction::Remove {
            which,
            revision,
            confirm,
        } => {
            let (named, drafted) = read_as(ctx, holds, &which, revision)?;
            checking::ours(&store::kept(ctx)?, &named, holds)?;
            if !confirm {
                return Ok(AnnounceFiltered::Unconfirmed {
                    id: named.id,
                    name: drafted.name,
                });
            }
            super::removed(ctx, &named, holds)?;
            Ok(AnnounceFiltered::Removed {
                id: named.id,
                name: drafted.name,
            })
        }
    }
}

/// Keep `drafted` in place of `replaced`, and say what that came to.
fn saved(
    ctx: &Ctx,
    drafted: &DraftedFilter,
    replaced: Option<&Named>,
    holds: Option<&Holds>,
) -> Result<AnnounceFiltered, Box<Problem>> {
    let saved = super::saved(ctx, drafted, replaced, holds)?;
    Ok(AnnounceFiltered::Kept {
        revision: revision_of(ctx, &saved.id)?,
        id: saved.id,
        takes_everything: saved.takes_everything,
    })
}

/// The revision the filter `id` is kept at, or none where it is not, as on a rehearsal of
/// a new one.
fn revision_of(ctx: &Ctx, id: &str) -> Result<Option<String>, Box<Problem>> {
    store::kept(ctx).map(|kept| kept.find(id).map(|one| one.revision.clone()))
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
/// that lemonfiber did not make; refused where its name is more than one of those.
fn standing(
    kept: &Filters,
    holds: Option<&Holds>,
    which: &Which,
) -> Result<(Named, DraftedFilter), Box<Problem>> {
    let is = |id: &str, name: &str| match which {
        Which::Id(wanted) => wanted == id,
        Which::Name(wanted) => wanted == name,
    };
    if let Some(one) = kept.iter().find(|one| is(&one.rule.id, &one.rule.name)) {
        let named = Named {
            id: one.rule.id.clone(),
            revision: Some(one.revision.clone()),
        };
        return Ok((named, drafted_of(&one.rule)));
    }
    let mut theirs = holds
        .into_iter()
        .flat_map(|holds| &holds.filters)
        .filter(|seen| !seen.ours && is(&seen.id, &seen.drafted.name));
    let seen = theirs.next().ok_or_else(checking::gone)?;
    if theirs.next().is_some() {
        return Err(checking::ambiguous(&seen.drafted.name));
    }
    let named = Named {
        id: seen.id.clone(),
        revision: Some(seen.revision.clone()),
    };
    Ok((named, seen.drafted.clone()))
}

/// `rule` as it would be given.
fn drafted_of(rule: &AnnounceRule) -> DraftedFilter {
    DraftedFilter {
        name: rule.name.clone(),
        enabled: rule.enabled,
        trackers: rule.trackers.clone(),
        destination: rule.destination.clone(),
        limit: Some(DraftedLimit {
            grabs: rule.cap.grabs.into(),
            per: rule.cap.per.word().to_owned(),
        }),
        wants: rule.wants.clone(),
        priority: rule.priority,
    }
}
