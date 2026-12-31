//! Reading and writing the change journal a reversal reads.
//!
//! Apart from the reversal itself because the two answer different questions and are
//! asked from different places: every command that changes something records it here,
//! and only a reversal reads what is recorded to put it back.

use std::path::Path;

use crate::config::held::Hold;
use crate::config::store;
use crate::error::{Diagnose as _, Problem, Remedy};
use crate::instant::Instant;
use crate::journal::{kept, scrubbed, store_of, Change, Journal, Seal};

/// The change journal saved at `path`, empty where none is there.
///
/// A torn final line — a crash caught mid-write by a build that wrote the journal in
/// place — is dropped rather than failing the whole read, so a reversal still has
/// every entry that fully landed to work from. Anything else that does not read is a
/// journal this build cannot read, and it is refused rather than read as the entries
/// around it: a reading that skipped a line would be a history with a change missing
/// from it, and the next record written from that reading would take the line off the
/// disk as well.
///
/// A value an earlier release sealed is opened here, with the key kept beside the file,
/// and a credential's value is replaced by its fingerprints, so what is held in memory
/// is what is written back. A value this machine has no key for is left sealed rather
/// than dropped where it is not a credential: which setting changed is still worth
/// reading where what it changed to is not, and every reader that could act on the
/// value asks whether it opened first.
///
/// # Errors
///
/// [`store::Failure::Unreadable`] where the file is there and cannot be read, or
/// holds a line before its last that is not a change.
pub fn journal_at(path: &Path) -> Result<Journal, store::Failure> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(store::Failure::Unreadable {
                path: path.to_path_buf(),
                reason: error.to_string(),
            })
        }
    };
    let seal = Seal::kept(path);
    let store = store_of(path)?;
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let last = lines.len().saturating_sub(1);
    let mut changes = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        match serde_json::from_str::<Change>(line) {
            Ok(change) => changes.push(scrubbed(&seal.opening(&change), &store)),
            Err(_) if at == last => {}
            Err(why) => {
                return Err(store::Failure::Unreadable {
                    path: path.to_path_buf(),
                    reason: format!(
                        "entry {} is not a change this build can read (column {}), so the \
                         journal is left as it is rather than read without it",
                        at + 1,
                        why.column()
                    ),
                })
            }
        }
    }
    Ok(Journal::replay(changes))
}

/// Add what a change made to the journal a reversal reads, keeping what is already there
/// and dropping what has fallen outside the bound.
///
/// What is already there is read back and written out again beneath the new entries,
/// because the journal is shared: the first-run wizard wrote what it applied, seeding
/// wrote what it wired, and a repair adding its own must not take either away. The read
/// is [`journal_at`]'s, so a journal it refuses is not written over: the new entries are
/// refused with it, and the file is left for somebody to look at.
///
/// The bound is applied on the way out, so the file itself stays inside it rather than
/// only the reading of it: a record trimmed on read would go on growing on disk, and the
/// horizon would be a claim about what is shown instead of about what is kept.
///
/// Written through the same seam every other record lemonfiber keeps goes through, so the
/// journal is created private to its owner and replaced whole. It holds what a value was
/// before it changed, and a record of an operator's configuration is not something to
/// leave world-readable because this one caller wrote it a different way.
///
/// Held from the reading to the writing, so two changes recorded at once are both in it.
///
/// Every change goes out with each credential's value replaced by its fingerprints, the
/// ones read back included, which is what takes the values out of a journal an earlier
/// release wrote, on the first change recorded after the upgrade.
///
/// # Errors
///
/// Where the journal there cannot be read, or the journal cannot be written. What the
/// caller does about it depends on whether its change is made yet: one recorded before
/// it acts does not act, and one recorded after says the change stands unrecorded
/// ([`unrecorded`]).
pub fn journalled(path: &Path, changes: &[Change]) -> Result<(), store::Failure> {
    if changes.is_empty() {
        return Ok(());
    }
    let _hold = holding(path)?;
    let mut held: Vec<Change> = journal_at(path)?.changes().to_vec();
    held.extend(changes.iter().cloned());
    written(path, &held)
}

/// Take what the household watched out of every change in the journal at `path`, answering
/// how many titles it said it of. A journal that says it of none is left as it is.
///
/// # Errors
///
/// Where the journal there cannot be read or written.
pub(crate) fn unwatched(path: &Path) -> Result<u64, store::Failure> {
    without(path, &|_| true)
}

/// The same, out of each change made up to `until` alone.
///
/// # Errors
///
/// Where the journal there cannot be read or written.
pub(crate) fn unwatched_until(path: &Path, until: Instant) -> Result<u64, store::Failure> {
    without(path, &|change| change.at <= until)
}

/// Take what the household watched out of each change `goes` picks in the journal at `path`,
/// held from the reading to the writing, so a change recorded meanwhile stays in it.
fn without(path: &Path, goes: &dyn Fn(&Change) -> bool) -> Result<u64, store::Failure> {
    let _hold = holding(path)?;
    let held = journal_at(path)?;
    let titles = watched(held.changes().iter().filter(|change| goes(change)));
    if titles > 0 {
        let without: Vec<Change> = held
            .changes()
            .iter()
            .cloned()
            .map(|change| {
                if goes(&change) {
                    change.unwatched()
                } else {
                    change
                }
            })
            .collect();
        written(path, &without)?;
    }
    Ok(titles)
}

/// How many titles `changes` say the household watched.
pub(crate) fn watched<'a>(changes: impl IntoIterator<Item = &'a Change>) -> u64 {
    let titles: std::collections::BTreeSet<(&str, String)> = changes
        .into_iter()
        .filter_map(Change::watched)
        .map(|(curator, title)| (curator, title.to_string()))
        .collect();
    u64::try_from(titles.len()).unwrap_or(u64::MAX)
}

/// The journal at `path`, held from its reading to its writing.
///
/// # Errors
///
/// Where it cannot be held.
fn holding(path: &Path) -> Result<Hold, store::Failure> {
    Hold::taken(path).map_err(|why| store::Failure::NotWritten {
        path: path.to_path_buf(),
        reason: why.to_string(),
    })
}

/// Write `held` as the journal at `path`, within the bound.
fn written(path: &Path, held: &[Change]) -> Result<(), store::Failure> {
    let store = store_of(path)?;
    let lines = kept(held)
        .iter()
        .filter_map(|change| serde_json::to_string(&scrubbed(change, &store)).ok())
        .fold(String::new(), |mut lines, line| {
            lines.push_str(&line);
            lines.push('\n');
            lines
        });
    store::write(path, &lines)?;
    Seal::retired(path);
    Ok(())
}

/// What a change that was made and could not be recorded amounts to.
///
/// The change stands: it was carried out before the record of it was written, and
/// saying it failed would send an operator to make it again. What it cannot be is put
/// back, because a reversal reads the journal and the journal does not have it — so
/// that is what is said, with the journal's own reason beneath it.
#[must_use]
pub fn unrecorded(what: &str, failure: &store::Failure) -> Problem {
    Problem::new(
        crate::error::codes::undo::CANNOT_SUCCEED,
        format!("{what} was done and could not be recorded, so it cannot be put back"),
        "The change stands. A reversal reads the change journal, and the journal does not \
         have this change in it.",
        Remedy::new("Check that lemonfiber's configuration directory can be written and has space"),
    )
    .caused_by(failure.problem())
}
