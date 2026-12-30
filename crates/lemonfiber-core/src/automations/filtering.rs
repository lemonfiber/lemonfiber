//! The announce filters the operator makes: kept here whole, each change journalled, and
//! refused before anything is kept where the watcher could not hold it.
//!
//! What a watcher holds is handed to it from here, so a filter lemonfiber keeps is the one
//! that counts, and one somebody made in the watcher's own screen is never among them until
//! the operator saves it here.

mod checking;
mod command;
mod store;

use crate::app::Ctx;
use crate::error::codes::announce;
use crate::error::Problem;
use crate::journal::{Change, Kind};
use crate::ports::service::{AnnounceChoices, AnnounceRule, AnnounceWants};

pub(crate) use command::commanded;
pub use command::{FilterAction, FilterChange, Wanting, Which};
pub(crate) use store::refiltered;
use store::Filters;

/// The operation the journal names a change to a filter by.
pub(crate) const OPERATION: &str = "announce filters";

/// The automation, as a refusal names it.
const AUTOMATION: &str = "the announce watcher";

/// What recording a change is called where it could not be.
const CHANGING: &str = "The change to the announce filter";

/// The bytes of randomness a filter's id is made from.
const ID_BYTES: usize = 16;

/// A limit as it was given, not checked yet.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct DraftedLimit {
    /// The most grabs, a whole number from 1.
    #[schemars(with = "u32")]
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

/// What was kept of a filter before a change, and what is kept after it.
type Moved = (Option<AnnounceRule>, Option<AnnounceRule>);

/// What becomes of one filter, decided over those kept: what it is from now on, or nothing
/// where it is removed.
type Deciding<'a> = dyn FnMut(&Filters) -> Result<Option<AnnounceRule>, Box<Problem>> + 'a;

/// What saving a filter came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saved {
    /// The id it is kept under, or would be on a rehearsal.
    pub(crate) id: String,
    /// Whether it takes everything its trackers announce, wanting nothing of a release.
    pub(crate) takes_everything: bool,
}

/// Keep `drafted`, in place of `replaced` where one is named, checked against what the
/// watcher `holds`; on a rehearsal, check it and keep nothing.
///
/// # Errors
///
/// Where the watcher could not be asked, the filter is refused, the one it replaces has
/// changed or is gone, or it cannot be kept or journalled.
pub(crate) fn saved(
    ctx: &Ctx,
    drafted: &DraftedFilter,
    replaced: Option<&Named>,
    holds: Option<&Holds>,
) -> Result<Saved, Box<Problem>> {
    let cap = checking::cap(drafted.limit.as_ref())?;
    let holds = holds.ok_or_else(|| {
        super::refused(
            announce::WATCHER_UNANSWERED,
            AUTOMATION,
            "it did not say what it holds".to_owned(),
        )
    })?;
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
    let id = match replaced.filter(|_| foreign.is_none()) {
        Some(named) => named.id.clone(),
        None => minted(ctx)?,
    };
    let rule = AnnounceRule {
        id: id.clone(),
        name: drafted.name.trim().to_owned(),
        enabled: drafted.enabled,
        trackers: drafted.trackers.clone(),
        destination: drafted.destination.clone(),
        cap,
        wants: drafted.wants.clone(),
        priority: drafted.priority,
    };
    let instead_of = foreign.map(|seen| seen.id.as_str());
    changed(ctx, &id, &mut |filters| {
        if let Some(named) = replaced.filter(|_| foreign.is_none()) {
            checking::unchanged(filters, named)?;
        }
        let own = replaced.filter(|_| foreign.is_none()).map(|_| id.as_str());
        checking::name_free(&rule.name, own, filters, &holds.filters, instead_of)?;
        if own.is_none() && filters.find(&id).is_some() {
            return Err(unnamed(
                "the id this machine made for the filter is another's",
            ));
        }
        Ok(Some(rule.clone()))
    })?;
    Ok(Saved {
        takes_everything: rule.wants.takes_everything(),
        id,
    })
}

/// Switch the filter `named` on where `enabled`, and off otherwise.
///
/// # Errors
///
/// Where lemonfiber does not keep it, it changed since it was read, or the change cannot be
/// kept or journalled.
pub(crate) fn switched(
    ctx: &Ctx,
    named: &Named,
    enabled: bool,
    holds: Option<&Holds>,
) -> Result<(), Box<Problem>> {
    changed(ctx, &named.id, &mut |filters| {
        let kept = checking::ours(filters, named, holds)?;
        Ok(Some(AnnounceRule { enabled, ..kept }))
    })
}

/// Remove the filter `named`.
///
/// # Errors
///
/// As [`switched`].
pub(crate) fn removed(ctx: &Ctx, named: &Named, holds: Option<&Holds>) -> Result<(), Box<Problem>> {
    changed(ctx, &named.id, &mut |filters| {
        checking::ours(filters, named, holds).map(|_| None)
    })
}

/// Change what is kept of the filter `id` to what `decide` answers of those kept, and
/// journal it; on a rehearsal, decide it and change nothing.
///
/// Decided under the hold the change is written under, so two callers who read the same
/// filter cannot both change it.
fn changed(ctx: &Ctx, id: &str, decide: &mut Deciding) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        return decide(&store::kept(ctx)?).map(drop);
    }
    let mut came_to: Result<Option<Moved>, Box<Problem>> = Ok(None);
    store::amended(ctx, &mut |filters| {
        came_to = decide(filters).map(|current| {
            let previous = filters.settle(id, current.clone());
            (previous != current).then_some((previous, current))
        });
    })?;
    match came_to? {
        None => Ok(()),
        Some((previous, current)) => journalled(ctx, id, previous, current),
    }
}

/// Journal that the filter `id` went from `previous` to `current`.
fn journalled(
    ctx: &Ctx,
    id: &str,
    previous: Option<AnnounceRule>,
    current: Option<AnnounceRule>,
) -> Result<(), Box<Problem>> {
    let target = current
        .as_ref()
        .or(previous.as_ref())
        .map_or(id, |rule| rule.name.as_str())
        .to_owned();
    let change = Change {
        at: ctx.stamp(),
        operation: OPERATION.to_owned(),
        target,
        kind: Kind::Filtered {
            id: id.to_owned(),
            previous: previous.map(Box::new),
            current: current.map(Box::new),
        },
    };
    crate::app::targets::layout(ctx)
        .map_or(Err(crate::config::store::Failure::Nowhere), |paths| {
            crate::app::recover::journalled(&paths.journal(), &[change])
        })
        .map_err(|failure| Box::new(crate::app::recover::unrecorded(CHANGING, &failure)))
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
    super::refused(announce::NO_FILTER_ID, AUTOMATION, why.to_owned())
}

#[cfg(test)]
mod tests;
