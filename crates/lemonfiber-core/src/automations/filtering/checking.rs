//! What a filter is refused for, before anything of it is kept.

use icu_normalizer::ComposingNormalizerBorrowed;

use crate::error::codes::announce::{
    ALREADY_TAKEN_OVER, BAD_FILTER, BAD_LIMIT, FILTER_CHANGED, FILTER_NAME_TAKEN, NOT_OURS,
    NO_FILTER_LIMIT, NO_SUCH_DESTINATION, NO_SUCH_FILTER, NO_SUCH_TRACKER, WATCHER_UNANSWERED,
};
use crate::error::{Code, Problem};
use crate::ports::service::{
    AnnounceChoices, AnnounceRule, AnnounceWants, CapPer, RuleCap, TEST_FILTER,
};

use super::super::announcing::AUTOMATION;
use super::store::Filters;
use super::{DraftedFilter, DraftedLimit, Holds, Named, Seen};

/// The most filters lemonfiber keeps.
const MOST_KEPT: usize = 200;

/// What a watcher keeps several values of one field apart by, which no value may hold.
const APART: char = ',';

/// The refusal `code`, saying `why`.
fn refused(code: Code, why: String) -> Box<Problem> {
    let said = format!("{AUTOMATION} was given nothing: {why}");
    Box::new(Problem::declared(code, said).with_detail(why))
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
        Box::new(refused(NO_FILTER_LIMIT, "the filter has no limit".to_owned()).about("limit"))
    })?;
    limit
        .grabs
        .as_u64()
        .and_then(|grabs| u32::try_from(grabs).ok())
        .filter(|grabs| *grabs > 0)
        .zip(per_named(&limit.per))
        .map(|(grabs, per)| RuleCap { grabs, per })
        .ok_or_else(|| {
            let why = format!("{} a {} is not a limit", limit.grabs, limit.per);
            Box::new(refused(BAD_LIMIT, why).about("limit"))
        })
}

/// The window `word` names, or none.
fn per_named(word: &str) -> Option<CapPer> {
    serde_json::from_value(serde_json::Value::from(word)).ok()
}

/// The word `per` is written as.
pub(super) fn per_word(per: CapPer) -> String {
    serde_json::to_value(per)
        .ok()
        .and_then(|word| word.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// `text` as a surface draws it: without what draws nothing, every run of space one, and each
/// letter written the one way its marks compose to.
fn drawn(text: &str) -> String {
    let shown: String = text.chars().filter(|letter| !hidden(*letter)).collect();
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(&shown)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `letter` is one no surface shows as it is.
fn hidden(letter: char) -> bool {
    letter.is_control() || lemonfiber_manifest::container::draws_nothing(letter)
}

/// Whether two names are drawn alike.
pub(super) fn same(one: &str, other: &str) -> bool {
    drawn(one) == drawn(other)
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
    for (field, count) in counted(drafted) {
        if count > AnnounceWants::MOST_VALUES {
            let most = AnnounceWants::MOST_VALUES;
            return Err(bad(field, format!("{count} values are more than {most}")));
        }
    }
    for (field, given, known) in [
        (
            "wants.resolutions",
            &wants.resolutions,
            &choices.resolutions,
        ),
        ("wants.sources", &wants.sources, &choices.sources),
        ("wants.codecs", &wants.codecs, &choices.codecs),
    ] {
        if let Some(value) = absent(given, known) {
            return Err(bad(field, format!("it knows no {value} for {field}")));
        }
    }
    for (field, given) in [
        ("wants.words", &wants.words),
        ("wants.without", &wants.without),
        ("wants.titles", &wants.titles),
        ("wants.groups", &wants.groups),
        ("wants.without_groups", &wants.without_groups),
        ("wants.categories", &wants.categories),
    ] {
        if let Some(value) = given.iter().find(|value| !holds_as_one(value)) {
            return Err(bad(
                field,
                format!(
                    "{value:?} cannot be held as one value: it is empty, longer than {} \
                     characters, or holds a comma or a character that is not shown",
                    AnnounceWants::LONGEST_VALUE
                ),
            ));
        }
    }
    match (wants.smallest, wants.largest) {
        (Some(smallest), Some(largest)) if smallest > largest => Err(bad(
            "wants.smallest",
            format!("{smallest} bytes at least is more than {largest} at most"),
        )),
        _ => Ok(()),
    }
}

/// Each list of `drafted`, by the field it is given as, with how many values it holds.
fn counted(drafted: &DraftedFilter) -> [(&'static str, usize); 11] {
    let wants = &drafted.wants;
    [
        ("trackers", drafted.trackers.len()),
        ("wants.words", wants.words.len()),
        ("wants.without", wants.without.len()),
        ("wants.titles", wants.titles.len()),
        ("wants.years", wants.years.len()),
        ("wants.resolutions", wants.resolutions.len()),
        ("wants.sources", wants.sources.len()),
        ("wants.codecs", wants.codecs.len()),
        ("wants.groups", wants.groups.len()),
        ("wants.without_groups", wants.without_groups.len()),
        ("wants.categories", wants.categories.len()),
    ]
}

/// Refuse a filter's `name` that is empty, too long, or holds a character no surface shows.
fn named(name: &str) -> Result<(), Box<Problem>> {
    let name = name.trim();
    if name.is_empty() {
        return Err(bad("name", "the filter has no name".to_owned()));
    }
    if name.chars().count() > AnnounceRule::LONGEST_NAME {
        return Err(bad(
            "name",
            format!(
                "the name is longer than {} characters",
                AnnounceRule::LONGEST_NAME
            ),
        ));
    }
    name.chars()
        .find(|letter| hidden(*letter))
        .map_or(Ok(()), |letter| {
            Err(bad(
                "name",
                format!(
                    "the name holds U+{:04X}, which is not shown",
                    u32::from(letter)
                ),
            ))
        })
}

/// The first of `given` that `known` does not hold.
fn absent<'a>(given: &'a [String], known: &[String]) -> Option<&'a String> {
    given.iter().find(|value| !known.contains(value))
}

/// Whether a watcher can hold `value` as one value of a field.
fn holds_as_one(value: &str) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= AnnounceWants::LONGEST_VALUE
        && !value.contains(APART)
        && !value.chars().any(hidden)
}

/// Refuse `name` where another filter is drawn alike: one kept, but for the one saved again,
/// `own`, the filter of the watcher's own test, or one the watcher holds that lemonfiber did not make, but for the `original` the
/// filter was made from.
///
/// # Errors
///
/// Where the name is taken.
pub(super) fn name_free(
    name: &str,
    own: Option<&str>,
    filters: &Filters,
    seen: &[Seen],
    original: Option<&str>,
) -> Result<(), Box<Problem>> {
    let kept = filters
        .iter()
        .any(|kept| Some(kept.rule.id.as_str()) != own && same(&kept.rule.name, name));
    if kept || same(TEST_FILTER, name) || held_as(name, seen, original) {
        let why = format!("a filter named {name} is there already");
        return Err(Box::new(refused(FILTER_NAME_TAKEN, why).about("name")));
    }
    Ok(())
}

/// Whether the watcher holds a filter somebody made there, but for the one it holds as
/// `original`, whose name is drawn like `name`.
pub(super) fn held_as(name: &str, seen: &[Seen], original: Option<&str>) -> bool {
    seen.iter()
        .any(|one| !one.ours && Some(one.id.as_str()) != original && same(&one.drafted.name, name))
}

/// Refuse one filter more than lemonfiber keeps.
///
/// # Errors
///
/// Where as many are kept as there can be.
pub(super) fn room(filters: &Filters) -> Result<(), Box<Problem>> {
    if filters.iter().count() < MOST_KEPT {
        return Ok(());
    }
    let why = format!("{MOST_KEPT} filters are kept already, which is as many as there can be");
    Err(refused(BAD_FILTER, why))
}

/// Whether `rule` was made from the filter the watcher holds as `original`.
fn made_from(rule: &AnnounceRule, original: &str) -> bool {
    let from = rule.original.as_ref();
    from.is_some_and(|from| from.id == original)
}

/// Why `filters` cannot stand together, or none where they can: two are drawn alike, or two
/// were made from one original.
pub(super) fn clash(filters: &Filters) -> Option<String> {
    let rules: Vec<&AnnounceRule> = filters.iter().map(|kept| &kept.rule).collect();
    rules.iter().enumerate().find_map(|(at, rule)| {
        rules.iter().skip(at + 1).find_map(|other| {
            if same(&rule.name, &other.name) {
                return Some(format!("it would leave two filters named {}", rule.name));
            }
            let original = rule.original.as_ref()?;
            made_from(other, &original.id).then(|| {
                format!(
                    "it would leave two filters made from {}, {} and {}",
                    original.name, rule.name, other.name
                )
            })
        })
    })
}

/// Refuse to make a second filter from the one the watcher holds as `original`.
///
/// # Errors
///
/// Where one kept was made from it.
pub(super) fn untaken(filters: &Filters, original: &str) -> Result<(), Box<Problem>> {
    filters
        .iter()
        .find(|kept| made_from(&kept.rule, original))
        .map_or(Ok(()), |kept| {
            let why = format!("the filter {} was made from it", kept.rule.name);
            Err(refused(ALREADY_TAKEN_OVER, why))
        })
}

/// Refuse a caller whose reading of `named` is not what is kept now.
///
/// # Errors
///
/// Where it is not kept, or was changed since.
pub(super) fn unchanged(filters: &Filters, named: &Named) -> Result<AnnounceRule, Box<Problem>> {
    let kept = filters.find(&named.id).ok_or_else(gone)?;
    if read_at(named, &kept.revision) {
        Ok(kept.rule.clone())
    } else {
        Err(stale(&kept.rule.name))
    }
}

/// The filter `named` as it is kept, for a change that is lemonfiber's own to make.
///
/// # Errors
///
/// Where the watcher `holds` it and lemonfiber did not make it, it is not kept, it was
/// changed since it was read, or it is not kept and the watcher was not asked whose it is.
pub(super) fn ours(
    filters: &Filters,
    named: &Named,
    holds: Option<&Holds>,
) -> Result<AnnounceRule, Box<Problem>> {
    if filters.find(&named.id).is_some() {
        return unchanged(filters, named);
    }
    let holds = holds.ok_or_else(unasked)?;
    let theirs = holds
        .filters
        .iter()
        .find(|seen| !seen.ours && seen.id == named.id);
    Err(theirs.map_or_else(gone, |theirs| {
        let why = format!("lemonfiber did not make the filter {}", theirs.drafted.name);
        refused(NOT_OURS, why)
    }))
}

/// Refuse to take over `seen`, read as `named`, where it changed since.
///
/// # Errors
///
/// Where it did.
pub(super) fn taken_over(named: &Named, seen: &Seen) -> Result<(), Box<Problem>> {
    if read_at(named, &seen.revision) {
        Ok(())
    } else {
        Err(stale(&seen.drafted.name))
    }
}

/// The refusal of what cannot be answered without asking the watcher what it holds.
pub(super) fn unasked() -> Box<Problem> {
    refused(
        WATCHER_UNANSWERED,
        "it did not say what it holds".to_owned(),
    )
}

/// Whether a caller read what it `named` as it stands now, at `revision`, or acts on it as
/// it stands.
fn read_at(named: &Named, revision: &str) -> bool {
    named
        .revision
        .as_deref()
        .is_none_or(|read| read == revision)
}

/// The refusal of a filter that is not there.
pub(super) fn gone() -> Box<Problem> {
    refused(NO_SUCH_FILTER, "there is no such filter".to_owned())
}

/// The refusal of a filter named `name` where more than one is drawn that way.
pub(super) fn ambiguous(name: &str) -> Box<Problem> {
    bad(
        "name",
        format!("more than one filter is named {name}, so which is meant cannot be told"),
    )
}

/// The refusal of a change to the filter `name`, read before another change to it.
fn stale(name: &str) -> Box<Problem> {
    refused(
        FILTER_CHANGED,
        format!("the filter {name} was changed since it was read"),
    )
}
