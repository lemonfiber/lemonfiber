//! What a filter is refused for, before anything of it is kept.

use crate::error::codes::announce::{
    BAD_FILTER, BAD_LIMIT, FILTER_CHANGED, NAME_TAKEN, NOT_OURS, NO_LIMIT, NO_SUCH_DESTINATION,
    NO_SUCH_FILTER, NO_SUCH_TRACKER, SET_IN_WATCHER,
};
use crate::error::{Code, Problem};
use crate::ports::service::{AnnounceChoices, AnnounceRule, CapPer, RuleCap};

use super::store::Filters;
use super::{DraftedFilter, DraftedLimit, Holds, Named, Seen, AUTOMATION};

/// The most characters a filter's name holds.
const LONGEST_NAME: usize = 100;

/// What a watcher keeps several values of one field apart by, which no value may hold.
const APART: char = ',';

/// The refusal `code`, saying `why`.
fn refused(code: Code, why: String) -> Box<Problem> {
    super::super::refused(code, AUTOMATION, why)
}

/// The refusal of what was given as `field`, saying `why`.
fn bad(field: &str, why: String) -> Box<Problem> {
    Box::new(refused(BAD_FILTER, why).about(field))
}

/// The cap `limit` names.
///
/// # Errors
///
/// Where there is none, or it is not a whole number from 1 in an hour, a day or a week.
pub(super) fn cap(limit: Option<&DraftedLimit>) -> Result<RuleCap, Box<Problem>> {
    let limit = limit.ok_or_else(|| {
        Box::new(refused(NO_LIMIT, "the filter has no limit".to_owned()).about("limit"))
    })?;
    limit
        .grabs
        .as_u64()
        .and_then(|grabs| u32::try_from(grabs).ok())
        .filter(|grabs| *grabs > 0)
        .zip(CapPer::named(&limit.per))
        .map(|(grabs, per)| RuleCap { grabs, per })
        .ok_or_else(|| {
            let why = format!("{} a {} is not a limit", limit.grabs, limit.per);
            Box::new(refused(BAD_LIMIT, why).about("limit"))
        })
}

/// Refuse `drafted` where a field of it holds what no filter can, or what `choices` does
/// not have.
///
/// # Errors
///
/// Which field it is, or which tracker or destination the watcher does not hold.
pub(super) fn fields(
    drafted: &DraftedFilter,
    choices: &AnnounceChoices,
) -> Result<(), Box<Problem>> {
    named(&drafted.name)?;
    if drafted.trackers.is_empty() {
        return Err(bad("trackers", "the filter names no tracker".to_owned()));
    }
    if let Some(tracker) = absent(&drafted.trackers, &choices.trackers) {
        let why = format!("it holds no tracker named {tracker}");
        return Err(Box::new(refused(NO_SUCH_TRACKER, why).about("trackers")));
    }
    if !choices
        .destinations
        .iter()
        .any(|destination| destination.name == drafted.destination)
    {
        let why = format!("it was handed no destination named {}", drafted.destination);
        return Err(Box::new(
            refused(NO_SUCH_DESTINATION, why).about("destination"),
        ));
    }
    let wants = &drafted.wants;
    for (field, given, known) in [
        ("resolutions", &wants.resolutions, &choices.resolutions),
        ("sources", &wants.sources, &choices.sources),
        ("codecs", &wants.codecs, &choices.codecs),
    ] {
        if let Some(value) = absent(given, known) {
            return Err(bad(field, format!("it knows no {value} among its {field}")));
        }
    }
    for (field, given) in [
        ("words", &wants.words),
        ("without", &wants.without),
        ("titles", &wants.titles),
        ("groups", &wants.groups),
        ("without_groups", &wants.without_groups),
        ("categories", &wants.categories),
    ] {
        if let Some(value) = given.iter().find(|value| !holds_as_one(value)) {
            return Err(bad(
                field,
                format!("{value:?} cannot be held as one value: it is empty, or holds a comma"),
            ));
        }
    }
    match (wants.smallest, wants.largest) {
        (Some(smallest), Some(largest)) if smallest > largest => Err(bad(
            "smallest",
            format!("{smallest} bytes at least is more than {largest} at most"),
        )),
        _ => Ok(()),
    }
}

/// Refuse a filter's `name` that is empty, too long, or holds a control character.
fn named(name: &str) -> Result<(), Box<Problem>> {
    let name = name.trim();
    if name.is_empty() {
        return Err(bad("name", "the filter has no name".to_owned()));
    }
    if name.chars().count() > LONGEST_NAME {
        return Err(bad(
            "name",
            format!("the name is longer than {LONGEST_NAME} characters"),
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(bad("name", "the name holds a control character".to_owned()));
    }
    Ok(())
}

/// The first of `given` that `known` does not hold.
fn absent<'a>(given: &'a [String], known: &[String]) -> Option<&'a String> {
    given.iter().find(|value| !known.contains(value))
}

/// Whether a watcher can hold `value` as one value of a field.
fn holds_as_one(value: &str) -> bool {
    !value.trim().is_empty() && !value.contains(APART) && !value.chars().any(char::is_control)
}

/// Refuse `rule` where another filter has its name: one kept, or one the watcher holds that
/// lemonfiber did not make, but for the one taken over, `instead_of`.
///
/// # Errors
///
/// Where the name is taken.
pub(super) fn name_free(
    rule: &AnnounceRule,
    filters: &Filters,
    seen: &[Seen],
    instead_of: Option<&str>,
) -> Result<(), Box<Problem>> {
    let kept = filters
        .iter()
        .any(|kept| kept.rule.id != rule.id && kept.rule.name == rule.name);
    let held = seen
        .iter()
        .any(|one| !one.ours && Some(one.id.as_str()) != instead_of && one.name == rule.name);
    if kept || held {
        let why = format!("a filter named {} is there already", rule.name);
        return Err(Box::new(refused(NAME_TAKEN, why).about("name")));
    }
    Ok(())
}

/// Refuse a caller whose reading of `named` is not what is kept now.
///
/// # Errors
///
/// Where it is not kept, or was changed since.
pub(super) fn unchanged(filters: &Filters, named: &Named) -> Result<AnnounceRule, Box<Problem>> {
    let kept = filters.find(&named.id).ok_or_else(gone)?;
    if kept.revision == named.revision {
        Ok(kept.rule.clone())
    } else {
        Err(stale(&kept.rule.name))
    }
}

/// The filter `named` as it is kept, for a change that is lemonfiber's own to make.
///
/// # Errors
///
/// Where the watcher `holds` it and lemonfiber did not make it, it is not kept, or it was
/// changed since it was read.
pub(super) fn ours(
    filters: &Filters,
    named: &Named,
    holds: Option<&Holds>,
) -> Result<AnnounceRule, Box<Problem>> {
    if let Some(theirs) = holds.and_then(|holds| {
        holds
            .filters
            .iter()
            .find(|seen| !seen.ours && seen.id == named.id)
    }) {
        let why = format!("lemonfiber did not make the filter {}", theirs.name);
        return Err(refused(NOT_OURS, why));
    }
    unchanged(filters, named)
}

/// Refuse to take over `seen`, read as `named`, where it changed since or holds settings
/// lemonfiber has no field for.
///
/// # Errors
///
/// Which of the two it is.
pub(super) fn taken_over(named: &Named, seen: &Seen) -> Result<(), Box<Problem>> {
    if seen.revision != named.revision {
        return Err(stale(&seen.name));
    }
    if seen.beyond > 0 {
        let why = format!(
            "the filter {} holds settings only its own screen has, {} of them",
            seen.name, seen.beyond
        );
        return Err(refused(SET_IN_WATCHER, why));
    }
    Ok(())
}

/// The refusal of a filter that is not there.
fn gone() -> Box<Problem> {
    refused(NO_SUCH_FILTER, "there is no such filter".to_owned())
}

/// The refusal of a change to the filter `name`, read before another change to it.
fn stale(name: &str) -> Box<Problem> {
    refused(
        FILTER_CHANGED,
        format!("the filter {name} was changed since it was read"),
    )
}
