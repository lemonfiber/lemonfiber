//! The announce filters the operator makes: kept here whole, each change journalled, and
//! refused before anything is kept where the watcher could not hold it.
//!
//! What a watcher holds is handed to it from here, so a filter lemonfiber keeps is the one
//! that counts, and one somebody made in the watcher's own screen is never among them until
//! the operator saves it here.

mod checking;
mod command;
mod handing;
mod reading;
mod store;
mod undoing;

use crate::app::Ctx;
use crate::error::codes::announce;
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::ports::service::{AnnounceChoices, AnnounceOriginal, AnnounceRule, AnnounceWants};

pub(crate) use command::commanded;
pub use command::{Condition, FilterAction, FilterChange, Wanting, Which};
pub(crate) use handing::{handed, Settling};
pub(crate) use reading::{concerned, holds_of, own, seen_as, waiting};
#[cfg(test)]
pub(crate) use store::kept_as;
pub(crate) use store::with_owed;
use store::Filters;
pub(crate) use undoing::{foretold, held_elsewhere, refiltered, unfilterable};

/// The operation the journal names a change to a filter by.
pub(crate) const OPERATION: &str = "announce filters";

/// The bytes of randomness a filter's id is made from.
const ID_BYTES: usize = 16;

/// A limit as it was given, not checked yet.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct DraftedLimit {
    /// The most grabs, a whole number from 1.
    #[schemars(with = "u32", range(min = 1))]
    pub grabs: serde_json::Number,
    /// What they are counted over: `hour`, `day` or `week`.
    pub per: String,
}

/// A filter as it was given, not checked yet.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct DraftedFilter {
    /// Its name.
    pub name: String,
    /// Whether it is on.
    pub enabled: bool,
    /// Each tracker it is held against, one or more, by the names the watcher gives them.
    pub trackers: Vec<String>,
    /// The one destination it delivers to.
    pub destination: String,
    /// The most it grabs inside a window. A filter without one is refused.
    #[serde(default)]
    pub limit: Option<DraftedLimit>,
    /// What it wants of a release; nothing is everything.
    #[serde(default)]
    pub wants: AnnounceWants,
    /// The order it is asked in, the highest first.
    #[serde(default)]
    pub priority: i32,
}

/// A filter the watcher holds, as far as keeping one asks of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The id it is named by: lemonfiber's own where lemonfiber made it, and the watcher's
    /// otherwise.
    pub(crate) id: String,
    /// What it is, as far as lemonfiber has fields for it.
    pub(crate) drafted: DraftedFilter,
    /// What the caller names it as it was read by.
    pub(crate) revision: String,
    /// Whether lemonfiber made it.
    pub(crate) ours: bool,
    /// How many of its settings lemonfiber has no field for.
    pub(crate) beyond: usize,
}

/// What the watcher holds, which a filter is checked against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Holds {
    /// What a filter can be made of.
    pub(crate) choices: AnnounceChoices,
    /// Each filter it holds.
    pub(crate) filters: Vec<Seen>,
}

/// The filter a caller acts on, as it read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Named {
    /// Its id.
    pub(crate) id: String,
    /// The revision it was read at, or none where the caller acts on it as it stands.
    pub(crate) revision: Option<String>,
}

/// What becomes of one filter, decided over those kept: what it is from now on, or nothing
/// where it is removed.
type Deciding<'a> = dyn FnMut(&Filters) -> Result<Option<AnnounceRule>, Box<Problem>> + 'a;

/// The revision a switched filter is at, and the filter it was made from.
type Switched = (Option<String>, Option<AnnounceOriginal>);

/// What saving a filter came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saved {
    /// The filter, as it is kept or would be.
    pub(crate) rule: AnnounceRule,
    /// The revision it is kept at, or none where nothing was kept.
    pub(crate) revision: Option<String>,
    /// How many settings of the filter it was made from do not come along.
    pub(crate) left_behind: usize,
}

/// Keep `drafted`, in place of `replaced` where one is named, checked against what the
/// watcher `holds`; where `rehearsed`, check it and keep nothing.
///
/// One somebody made in the watcher's own screen is not written over: the filter kept is a
/// new one that names it as its original.
///
/// # Errors
///
/// Where the watcher could not be asked, the filter is refused, the one it replaces has
/// changed, is gone or was taken over before, or it cannot be kept or journalled.
pub(crate) fn saved(
    ctx: &Ctx,
    drafted: &DraftedFilter,
    replaced: Option<&Named>,
    holds: Option<&Holds>,
    rehearsed: bool,
) -> Result<Saved, Box<Problem>> {
    let cap = checking::cap(drafted.limit.as_ref())?;
    let holds = holds.ok_or_else(checking::unasked)?;
    checking::fields(drafted, &holds.choices)?;
    let foreign = replaced.and_then(|named| {
        holds
            .filters
            .iter()
            .find(|seen| !seen.ours && seen.id == named.id)
    });
    if let (Some(named), Some(seen)) = (replaced, foreign) {
        checking::taken_over(named, seen)?;
    }
    let own = replaced.filter(|_| foreign.is_none());
    let id = match own {
        Some(named) => named.id.clone(),
        None => minted(ctx)?,
    };
    let mut rule = AnnounceRule {
        id: id.clone(),
        name: drafted.name.trim().to_owned(),
        enabled: drafted.enabled,
        trackers: drafted.trackers.clone(),
        destination: drafted.destination.clone(),
        cap,
        wants: drafted.wants.clone(),
        priority: drafted.priority,
        original: foreign.map(|seen| AnnounceOriginal {
            id: seen.id.clone(),
            name: seen.drafted.name.clone(),
            was_on: seen.drafted.enabled,
        }),
    };
    let taken = foreign.map(|_| id.as_str());
    let revision = changed(ctx, (&id, taken), rehearsed, &mut |filters| {
        if let Some(named) = own {
            rule.original = checking::unchanged(filters, named)?.original;
        } else {
            checking::room(filters)?;
        }
        if let Some(seen) = foreign {
            checking::untaken(filters, &seen.id)?;
            if let Some(original) = rule.original.as_mut() {
                original.was_on |= filters.to_be_on_again(&seen.id);
            }
        }
        let original = rule.original.as_ref().map(|original| original.id.as_str());
        checking::name_free(
            &rule.name,
            own.map(|named| named.id.as_str()),
            filters,
            &holds.filters,
            original,
        )?;
        if own.is_none() && filters.find(&id).is_some() {
            return Err(unnamed(
                "the id this machine made for the filter is another's",
            ));
        }
        Ok(Some(rule.clone()))
    })?;
    Ok(Saved {
        rule,
        revision,
        left_behind: foreign.map_or(0, |seen| seen.beyond),
    })
}

/// Switch the filter `named` on where `enabled`, and off otherwise, answering the revision
/// it is at and the filter it was made from. One is switched on only where the watcher has
/// what it names, and switched off whether or not the watcher answers.
///
/// # Errors
///
/// Where lemonfiber does not keep it, it changed since it was read, the watcher could not
/// be asked for one switched on or lacks what it names, or the change cannot be kept or
/// journalled.
pub(crate) fn switched(
    ctx: &Ctx,
    named: &Named,
    enabled: bool,
    holds: Option<&Holds>,
) -> Result<Switched, Box<Problem>> {
    let mut original = None;
    let revision = changed(ctx, (&named.id, None), ctx.dry_run, &mut |filters| {
        let kept = checking::ours(filters, named, holds)?;
        if enabled {
            let holds = holds.ok_or_else(checking::unasked)?;
            checking::fields(&command::drafted_of(&kept), &holds.choices)?;
        }
        original.clone_from(&kept.original);
        Ok(Some(AnnounceRule { enabled, ..kept }))
    })?;
    Ok((revision, original))
}

/// Remove the filter `named`; where `rehearsed`, only check that it would be.
///
/// # Errors
///
/// Where lemonfiber does not keep it, it changed since it was read, or the change cannot be
/// kept or journalled.
pub(crate) fn removed(
    ctx: &Ctx,
    named: &Named,
    holds: Option<&Holds>,
    rehearsed: bool,
) -> Result<(), Box<Problem>> {
    changed(ctx, (&named.id, None), rehearsed, &mut |filters| {
        checking::ours(filters, named, holds).map(|_| None)
    })
    .map(drop)
}

/// Change what is kept of the filter `id` to what `decide` answers of those kept, journal
/// it, and answer the revision it is at; where `rehearsed`, decide it and change nothing.
///
/// One that `takes_over` a filter is noted as owing that one's switching off in the same
/// write.
///
/// Decided, kept, journalled and answered under one hold, so two callers who read the same
/// filter cannot both change it, and neither is answered with what the other left.
fn changed(
    ctx: &Ctx,
    (id, takes_over): (&str, Option<&str>),
    rehearsed: bool,
    decide: &mut Deciding,
) -> Result<Option<String>, Box<Problem>> {
    if rehearsed {
        let filters = store::kept(ctx)?;
        decide(&filters)?;
        return Ok(filters.find(id).map(|kept| kept.revision.clone()));
    }
    let mut revision = None;
    store::amended(ctx, &mut |filters| {
        let current = decide(filters)?;
        let (previous, left) = filters.settle(id, current.clone());
        revision.clone_from(&left);
        if let Some(taken) = takes_over {
            filters.takes_over(taken);
        }
        Ok(if previous == current {
            Vec::new()
        } else {
            vec![entry((ctx.stamp(), OPERATION), id, previous, current, left)]
        })
    })?;
    Ok(revision)
}

/// The journal's entry of the filter `id` going from `previous` to `current`, `at` that moment
/// by `operation`, leaving it at `revision`.
fn entry(
    (at, operation): (Instant, &str),
    id: &str,
    previous: Option<AnnounceRule>,
    current: Option<AnnounceRule>,
    revision: Option<String>,
) -> Change {
    let target = current
        .as_ref()
        .or(previous.as_ref())
        .map_or(id, |rule| rule.name.as_str())
        .to_owned();
    Change {
        at,
        operation: operation.to_owned(),
        target,
        kind: Kind::Filtered {
            id: id.to_owned(),
            previous: previous.map(Box::new),
            current: current.map(Box::new),
            revision,
        },
    }
}

/// An id no filter has had.
fn minted(ctx: &Ctx) -> Result<String, Box<Problem>> {
    ctx.seams
        .random
        .bytes(ID_BYTES)
        .filter(|bytes| bytes.len() == ID_BYTES)
        .map(|bytes| crate::secret::render(&bytes))
        .ok_or_else(|| unnamed("this machine gave no randomness to name the filter by"))
}

/// The refusal of a filter no id of its own could be made for, saying `why`.
fn unnamed(why: &str) -> Box<Problem> {
    super::refused(
        announce::NO_FILTER_ID,
        super::announcing::AUTOMATION,
        why.to_owned(),
    )
}

#[cfg(test)]
pub(super) mod tests;
