//! What lemonfiber keeps on this machine, where, and why — and taking it off.
//!
//! Every location is written down already: [`crate::config::paths`] is the layout,
//! and each accessor there carries a sentence saying what it is for. What was
//! missing is that the sentence is a doc comment — a contributor reads it, an
//! operator cannot — so the *why* is declared here in words somebody can act on,
//! and a guard holds the two lists to each other by reading the layout's own source:
//! a location the layout gains and this does not is red before anybody has to notice
//! it in review.
//!
//! **Two directories and nothing outside them.** Everything in the layout sits under
//! the configuration base or the data base, which the layout's own tests already
//! hold, and that is what makes removal checkable rather than maintained: forgetting
//! is those two trees, and *all locally stored lemonfiber data* is exactly what is
//! in them.
//!
//! What sits beside them is named too, and named as not ours. The library is the
//! operator's, written by the services under a path they chose; the containers and
//! images are the engine's. Neither is removed — and somebody reading a list of what
//! is stored is owed the reason the library is absent from it as much as they are
//! owed the entries.

mod kept;
pub(crate) mod run;

pub use run::REFUSALS;

use serde::Serialize;

use crate::config::paths::Paths;
use crate::uninstall::Backups;

pub use kept::{beside, every};

/// One thing lemonfiber keeps on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Kept {
    /// What it is, in the operator's words.
    pub what: String,
    /// Where it is, in full.
    pub at: String,
    /// Why it is kept.
    pub why: String,
    /// Whether it holds a credential, which is what decides how carefully a copy of
    /// it has to be treated.
    pub secret: bool,
}

/// A directory everything lemonfiber keeps sits under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Root {
    /// The directory itself.
    pub at: String,
    /// What lives under it, and what losing it would cost.
    pub what: String,
}

/// Something on this machine that lemonfiber neither keeps nor removes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "StoredBeside")]
pub struct Beside {
    /// What it is.
    pub what: String,
    /// Whose it is, and why it is not lemonfiber's to take away.
    pub why: String,
}

/// Something a removal could not take away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "StoredLeft")]
pub struct Left {
    /// The path that is still there.
    pub at: String,
    /// What the machine said about it, so it can be finished by hand.
    pub why: String,
}

/// A service's own files among what is kept: what it wrote itself, which nothing can make
/// again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "StoredService")]
pub struct Service {
    /// The service, by its id.
    pub service: String,
    /// Each directory of its own there is.
    pub at: Vec<String>,
    /// Each directory among them people put things in, with what it holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spared: Vec<crate::model::Spared>,
}

/// A job this machine keeps running for lemonfiber.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "StoredJob")]
pub struct Job {
    /// The name it is installed under.
    pub name: String,
    /// What it does.
    pub what: String,
    /// Why a removal leaves it, where it is another installation's.
    pub kept: Option<String>,
}

/// Whether anything was removed on this run, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "state", rename_all = "kebab-case")]
#[schemars(rename = "StoredRemoval")]
pub enum Removal {
    /// Nobody asked. This is a listing.
    NotAsked,
    /// Asked for without the agreement it takes, so nothing was touched.
    Unconfirmed,
    /// Carried out.
    Done {
        /// The directories that are gone.
        gone: Vec<String>,
        /// What could not be removed, each with the reason.
        left: Vec<Left>,
    },
}

/// Everything lemonfiber keeps on this machine, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Stored {
    /// The two directories all of it lives under.
    pub roots: Vec<Root>,
    /// Each thing kept, configuration first and then what can be made again.
    pub kept: Vec<Kept>,
    /// Each service whose own files lie in those directories, and so go with them.
    pub services: Vec<Service>,
    /// Why which directories people put things in could not be read, so that none is named among
    /// the services' files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unmarked: Option<String>,
    /// Each job this machine keeps running for lemonfiber, which a removal takes off it but
    /// for another installation's. Nothing where they could not be read.
    pub jobs: Option<Vec<Job>>,
    /// Each service still running, by its id, which a removal is refused for. Nothing where
    /// the container engine did not say.
    pub running: Option<Vec<String>>,
    /// What this listing names itself, where a removal was asked for and the container engine did
    /// not say whether a service still runs: given back as `unseen`, exactly this goes all the
    /// same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreement: Option<String>,
    /// The backups, where they are all that is left of what lemonfiber keeps here.
    pub only_backups: Option<Backups>,
    /// That a removal makes no backup, and how to keep what it takes.
    pub backup: String,
    /// What is on this machine that is not lemonfiber's to keep or remove.
    pub beside: Vec<Beside>,
    /// Whether this run removed any of it.
    pub removal: Removal,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

/// What lemonfiber keeps beneath this layout.
#[must_use]
pub fn stored(paths: &Paths, removal: Removal) -> Stored {
    Stored {
        rehearsed: false,
        roots: kept::roots(paths),
        kept: every().map(|entry| entry.against(paths)).collect(),
        services: Vec::new(),
        unmarked: None,
        jobs: None,
        running: None,
        agreement: None,
        only_backups: None,
        backup: unkept(paths),
        beside: beside(),
        removal,
    }
}

/// What is said of a backup before everything kept is removed.
fn unkept(paths: &Paths) -> String {
    format!(
        "Removing this makes no backup first. To keep a copy, run lemonfiber backup and move the \
         archive out of {}, which goes too.",
        paths.backups().display()
    )
}

/// What is said of the backups before a removal takes them, where they are all there is.
fn last_of_it(left: &Backups) -> String {
    format!(
        "Nothing else on this machine holds what is in them. To keep one, move it out of {} \
         first.",
        left.at
    )
}

#[cfg(test)]
mod tests;
