//! Where the disk went, when it runs out, and what can be got back.
//!
//! A media stack's natural trajectory is to fill whatever disk it is given, and a
//! full disk is the worst common failure because it breaks everything at once —
//! downloads stall, imports fail, and the services' own databases stop being able
//! to write, which is how a space problem becomes a data-loss problem.
//!
//! Three decisions shape everything here.
//!
//! **Exhaustion is projected rather than reported.** Free space is a lagging
//! indicator; what matters is free space against what is already committed to
//! landing on it. A warning that arrives when the disk is full is a description.
//!
//! **Nothing is ever deleted unasked.** What is reclaimable is identified and
//! offered, and taking it needs an answer. The operator may have something
//! irreplaceable and no heuristic is worth that risk, so the rule is absolute
//! rather than threshold-dependent: there is no level at which this product
//! removes media because it decided to.
//!
//! **The accounting counts underlying files, not names.** With hardlinks working —
//! which is the arrangement this whole product exists to keep working — a file in
//! the downloads tree and in the library is one file. Summing the two listings
//! reports twice what is there, and every figure built on that sum is wrong by the
//! same amount, including which cleanup looks worth doing.
//!
//! The two readings are both kept. What the tree would take on a filesystem that
//! could not link is what somebody is quoted when they think about moving it; what
//! it occupies is what the volume has lost.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub mod category;
pub mod letting;
pub mod level;
pub mod outsized;
pub(crate) mod run;
pub(crate) mod starting;
pub mod survey;
pub mod tally;
pub mod unpacked;
pub mod volume;
pub mod waste;

pub use category::{Category, Consumption, Reclaim};
pub use letting::{Gone, Letting, WHAT_GOES};
pub use level::Level;
pub use outsized::Outsized;
pub use survey::Survey;
pub use tally::{Counting, Tally};
pub use volume::{Freshness, Role, Room, Volume};
pub use waste::{Candidate, Standing, RATIO_CONSEQUENCE};

use crate::error::codes::space::{
    HALTED, NOTHING_TO_ASK, NOT_HELD, NOT_ON_OFFER, NOWHERE_TO_MEASURE, NO_ROOM_TO_START,
    WALK_REFUSED,
};
use crate::error::Code;
use crate::ports::occupancy::Occupant;
use crate::ports::service::Seeded;

/// Every refusal the account of the disk, letting one download go, or an act that would stop a
/// service without the room to start again answers with, which a client names by its code.
pub const REFUSALS: [Code; 5] = [
    NOWHERE_TO_MEASURE,
    NOTHING_TO_ASK,
    NOT_HELD,
    NOT_ON_OFFER,
    NO_ROOM_TO_START,
];

/// An import that stopped part-way, in the words of whatever stopped it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Interrupted {
    /// What the service calls it.
    pub name: String,
    /// What is on disk for it already, where the walk could find it.
    pub partial: u64,
    /// What the service said, verbatim.
    pub said: String,
}

/// An import the service has stopped making progress on, as one read found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stalled {
    /// What the service calls it.
    pub name: String,
    /// What the service said about why, where it said anything.
    pub said: Option<String>,
}

/// What became of an answered cleanup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Reclaimed {
    /// Whether this was a rehearsal. Rehearsed, `gone` and `bytes` are what would have
    /// been taken and nothing was: no room was freed.
    pub rehearsed: bool,
    /// The paths that were taken, or would have been in a rehearsal.
    pub gone: Vec<String>,
    /// What they occupied.
    pub bytes: u64,
    /// What could not be taken, and what the platform said about it.
    pub left: Vec<Left>,
}

/// Something a cleanup could not take.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "SpaceLeft")]
pub struct Left {
    /// Where it is.
    pub at: String,
    /// What the platform said, verbatim.
    pub why: String,
}

/// Everything one reckoning is made from, gathered before any of it is judged.
///
/// A struct rather than a dozen arguments, and gathered whole before anything is
/// decided, so that every figure in one report describes one moment. Two readings
/// taken a second apart can disagree about a disk that filled between them, and a
/// report assembled from both would be internally inconsistent in a way nobody
/// could see.
#[derive(Debug, Default)]
pub struct Measured {
    /// The volumes watched, in the order they are reported.
    pub volumes: Vec<Volume>,
    /// The data location, which the walk below is relative to.
    pub root: PathBuf,
    /// What the walk beneath the data location found, kept as the reckoning reads it.
    pub data: Survey,
    /// What the services keep of their own.
    pub services: Tally,
    /// What the download clients still have to write.
    pub landing: u64,
    /// The completed downloads the clients are still holding.
    pub held: Vec<Seeded>,
    /// What the services still have in their queues, by the name both sides use.
    pub awaited: BTreeSet<String>,
    /// The imports that have stopped making progress.
    pub stalled: Vec<Stalled>,
    /// What the operator asked to be left alone, by the same name.
    pub marked: BTreeSet<String>,
}

/// Where the disk stands, what is on it, and what could be got back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Reckoning {
    /// The volumes watched. Either filling stops the stack, so both are reported
    /// whether or not they are the same drive.
    pub volumes: Vec<Volume>,
    /// Where the stack stands, which is where its worst volume stands.
    pub level: Level,
    /// Whether new acquisitions are halted to keep the services writable.
    pub halted: bool,
    /// Where the room went, one line per tree plus the services' own files, and
    /// one line for what is committed but has not landed yet.
    pub consumption: Vec<Consumption>,
    /// What of that room could be got back, and what each would cost.
    ///
    /// A second reading of bytes already counted above rather than more of them: a
    /// seeding torrent's file is in the tree it lives in *and* here. Summing the
    /// two lists together would double what is on the disk, which is the mistake
    /// this whole module is arranged to avoid.
    pub reclaimable: Vec<Consumption>,
    /// The completed downloads, each with where it stands and what removing it
    /// would cost.
    pub candidates: Vec<Candidate>,
    /// The files far enough out of line with the rest to be worth pointing at.
    pub outsized: Vec<Outsized>,
    /// The imports that stopped part-way, with what is on disk for each.
    pub interrupted: Vec<Interrupted>,
    /// What this offer names itself, so an answer to it can say which offer it was
    /// answering. The answer is this name, and nothing else is a yes to a cleanup.
    pub agreement: String,
    /// What became of an answered cleanup, where the offer was answered.
    pub reclaimed: Option<Reclaimed>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

impl Reckoning {
    /// The paths an answered cleanup would take.
    ///
    /// Only what costs nothing: the downloads nothing ever imported, and the
    /// archive parts whose contents are already unpacked beside them. Everything
    /// else reclaimable is named in the report and left with the operator, because
    /// what it costs is not this product's to weigh.
    #[must_use]
    pub fn offering(&self, measured: &Measured) -> Vec<Occupant> {
        self.of_categories(measured, &[Category::Orphaned, Category::Extracted])
    }

    /// The paths an answered cleanup would take of `categories` alone.
    #[must_use]
    pub fn of_categories(&self, measured: &Measured, categories: &[Category]) -> Vec<Occupant> {
        let mut offered: Vec<Occupant> = Vec::new();
        if categories.contains(&Category::Orphaned) {
            let taking: BTreeSet<&str> = self
                .candidates
                .iter()
                .filter(|candidate| candidate.offered())
                .map(|candidate| candidate.name.as_str())
                .collect();
            offered.extend(
                measured
                    .data
                    .holding()
                    .iter()
                    .filter(|occupant| belongs_to_any(&occupant.path, &taking))
                    .cloned(),
            );
        }
        if categories.contains(&Category::Extracted) {
            let unpacking = measured.data.unpacking();
            offered.extend(unpacked::already_unpacked(&unpacking).into_iter().cloned());
        }
        offered.sort_by(|left, right| left.path.cmp(&right.path));
        offered.dedup_by(|left, right| left.path == right.path);
        offered
    }
}

impl Reckoning {
    /// The categories `only` names, each one this offer holds as costing nothing, or the
    /// first word it does not; every category it holds where `only` names none.
    ///
    /// # Errors
    ///
    /// The first word in `only` that names no category this offer holds as costing nothing.
    pub fn narrowed<'a>(&self, only: &'a [String]) -> Result<Vec<Category>, &'a str> {
        if only.is_empty() {
            return Ok(vec![Category::Orphaned, Category::Extracted]);
        }
        only.iter()
            .map(|word| {
                Category::costing_nothing(word)
                    .filter(|category| {
                        self.reclaimable
                            .iter()
                            .any(|line| line.category == *category && line.any())
                    })
                    .ok_or(word.as_str())
            })
            .collect()
    }
}

/// Whether a walked file belongs to any of these named downloads.
fn belongs_to_any(path: &Path, names: &BTreeSet<&str>) -> bool {
    names.iter().any(|name| survey::belongs(path, name))
}

/// Judge what was measured.
///
/// Everything here is decided from the values handed in and nothing is kept
/// between runs, which is what makes space freed outside this product clear the
/// condition: the next reckoning measures the disk as it now is and has no earlier
/// verdict to carry forward.
#[must_use]
pub fn reckon(measured: &Measured) -> Reckoning {
    let candidates = waste::candidates(
        &measured.held,
        &measured.awaited,
        &measured.marked,
        measured.data.holding(),
    );
    let level = Level::worst(measured.volumes.iter().map(|volume| volume.level));
    let mut reckoned = Reckoning {
        rehearsed: false,
        volumes: measured.volumes.clone(),
        halted: level.halts(),
        level,
        consumption: consumption(measured),
        reclaimable: reclaimable(measured, &candidates),
        outsized: outsized::outsized(measured.data.typical(), measured.data.largest()),
        interrupted: interrupted(measured, &candidates),
        candidates,
        agreement: String::new(),
        reclaimed: None,
    };
    reckoned.agreement = naming(&reckoned.offering(measured));
    reckoned
}

/// Where the room went.
///
/// The trees are counted through one running count rather than each on its own,
/// so a file the downloads tree and the library both hold is charged once across
/// the whole report — which is the difference between a total that matches the
/// volume and one that is twice it.
fn consumption(measured: &Measured) -> Vec<Consumption> {
    let mut lines: Vec<Consumption> = measured
        .data
        .trees()
        .into_iter()
        .map(|(name, tally)| Consumption::of(Category::Tree(name), tally))
        .collect();
    lines.push(Consumption::of(Category::Services, measured.services));
    lines.push(Consumption::of(
        Category::Landing,
        Tally {
            logical: measured.landing,
            physical: measured.landing,
            files: 0,
            shared: 0,
        },
    ));
    lines.retain(Consumption::any);
    lines
}

/// What of that room could be got back.
fn reclaimable(measured: &Measured, candidates: &[Candidate]) -> Vec<Consumption> {
    let mut lines = vec![
        Consumption::of(
            Category::Orphaned,
            standing_tally(measured, candidates, |standing| {
                matches!(standing, Standing::NeverImported)
            }),
        ),
        Consumption::of(
            Category::Seeding,
            standing_tally(measured, candidates, |standing| {
                matches!(standing, Standing::Seeding { .. })
            }),
        ),
        Consumption::of(
            Category::Extracted,
            Counting::default().count(
                &unpacked::already_unpacked(&measured.data.unpacking())
                    .into_iter()
                    .cloned()
                    .collect::<Vec<Occupant>>(),
            ),
        ),
        Consumption::of(
            Category::Unmanaged,
            standing_tally(measured, candidates, |standing| {
                matches!(standing, Standing::LeftAlone)
            }),
        ),
    ];
    lines.retain(Consumption::any);
    lines
}

/// What the downloads standing one particular way occupy, counted off the walk.
///
/// Off the walk rather than off the client's own byte counts, because the client
/// reports what the torrent is and the walk reports what the disk holds — and on a
/// linked stack those differ by exactly the thing this module exists to get right.
fn standing_tally(
    measured: &Measured,
    candidates: &[Candidate],
    wanted: fn(Standing) -> bool,
) -> Tally {
    let names: BTreeSet<&str> = candidates
        .iter()
        .filter(|candidate| wanted(candidate.standing))
        .map(|candidate| candidate.name.as_str())
        .collect();
    let files: Vec<Occupant> = measured
        .data
        .holding()
        .iter()
        .filter(|occupant| belongs_to_any(&occupant.path, &names))
        .cloned()
        .collect();
    Counting::default().count(&files)
}

/// The imports that stopped part-way, with what is on disk for each.
///
/// Reported whatever the level, because an import that stopped is worth knowing
/// about either way — and reported *with* the cleanup above it when the disk is
/// what stopped it, so the retry has somewhere to go.
fn interrupted(measured: &Measured, candidates: &[Candidate]) -> Vec<Interrupted> {
    measured
        .stalled
        .iter()
        .map(|stalled| Interrupted {
            partial: candidates
                .iter()
                .find(|candidate| candidate.name == stalled.name)
                .map_or(0, |candidate| candidate.bytes),
            name: stalled.name.clone(),
            said: stalled
                .said
                .clone()
                .unwrap_or_else(|| "the service gave no reason".to_owned()),
        })
        .collect()
}

/// What this offer names itself.
///
/// Built from every path an answer would take and what each occupies, so an answer
/// given against one listing cannot be spent on a different one: a download that
/// has finished seeding since the offer was read, or an archive part that has been
/// unpacked beside, makes this a different name, and the answer is refused rather
/// than acting on something nobody saw.
fn naming(offered: &[Occupant]) -> String {
    let words: Vec<String> = offered
        .iter()
        .map(|occupant| format!("{}:{}", occupant.path.display(), occupant.bytes))
        .collect();
    crate::agreement::over(&words.iter().map(String::as_str).collect::<Vec<&str>>())
}

/// Each of `volumes` that is low, fullest first, one holding both the films and the services'
/// own files once: as the services', whose filling costs more.
#[must_use]
pub(crate) fn low(volumes: Vec<Volume>) -> Vec<Volume> {
    let services: Vec<Volume> = volumes
        .iter()
        .filter(|volume| volume.role == Role::Services)
        .cloned()
        .collect();
    let mut low: Vec<Volume> = volumes
        .into_iter()
        .filter(|volume| volume.level >= Level::Warning)
        .filter(|volume| {
            volume.role == Role::Services || !services.iter().any(|one| one.shares_with(volume))
        })
        .collect();
    low.sort_by_key(|volume| std::cmp::Reverse(volume.level));
    low
}

#[cfg(test)]
mod tests;
