//! What a restore does with the keys a backup would bring back: none that was taken away since
//! opens anything after it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;

use super::settled::Settled;
use crate::app::plugins::granting::keys::said;
use crate::app::Ctx;
use crate::archive::Fault;
use crate::backup::Area;
use crate::config::paths::Paths;
use crate::config::store::Failure;
use crate::credential::Opens;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::keys::{Held, Kept, Record, Unkept, FILE};

/// A key that opens what it opened again, since this machine keeps no record to tell whether it
/// was revoked by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoredKey")]
pub struct Again {
    /// What it is called.
    pub name: String,
    /// The command that revokes it.
    pub revoke: String,
}

/// What a restore of `areas` over `paths` corrects its keys by, where it replaces lemonfiber's
/// own configuration.
///
/// # Errors
///
/// Where the keys cannot be held, or the record of them is there and cannot be read.
pub(super) async fn standing(
    ctx: &Ctx,
    paths: &Paths,
    areas: &[Area],
) -> Result<Option<Standing>, Box<Problem>> {
    let config = paths.config_dir();
    if !areas.iter().any(|area| area.target == config) {
        return Ok(None);
    }
    Standing::taken(config, ctx.stamp()).await.map(Some)
}

/// The keys of this machine as they stood before a restore, held until it is over so none is made
/// or revoked meanwhile.
pub(super) struct Standing {
    /// The hold on them, where they are kept anywhere.
    _held: Option<Held>,
    /// What the restore corrects by them.
    correcting: Arc<Correcting>,
}

/// What a restored configuration directory is corrected by.
struct Correcting {
    /// The configuration directory the restore replaces.
    config: PathBuf,
    /// The record as it stood, where there was one.
    today: Option<Kept>,
    /// When the restore began.
    now: Instant,
    /// What correcting a copy of it came to.
    came: Mutex<Came>,
}

/// What correcting the copy of a configuration directory came to.
#[derive(Clone, Default)]
struct Came {
    /// Each key that was revoked before the restore and that the backup held as standing.
    again: Vec<Record>,
    /// Each claim the backup held uncollected.
    claims: Vec<Record>,
    /// Each service whose key the core dropped, by what it opened.
    dropped: BTreeSet<(String, Opens)>,
    /// Why a file of those keys could not be read.
    unread: Vec<String>,
}

impl Came {
    /// Note each service whose key the file `at` one of `door`'s holds, or why it cannot be told.
    fn reading(&mut self, door: &Door, dir: &Path) {
        match (door.keyed)(&dir.join(door.file)) {
            Ok(keyed) => self
                .dropped
                .extend(keyed.into_keys().map(|service| (service, door.opens))),
            Err(failure) => {
                let why = said(failure.problem());
                if !self.unread.contains(&why) {
                    self.unread.push(why);
                }
            }
        }
    }
}

impl Standing {
    /// The keys kept in the configuration directory `config`, held and read, for a restore begun
    /// at `now`.
    ///
    /// # Errors
    ///
    /// Where they cannot be held, or the record is there and cannot be read.
    async fn taken(config: &Path, now: Instant) -> Result<Self, Box<Problem>> {
        let refused = |why: Unkept| Box::new(crate::keys::run::unkept(why));
        let path = config.join(FILE);
        let kept = !matches!(config.try_exists(), Ok(false));
        let held = if kept {
            Some(Held::taken(&path).await.map_err(refused)?)
        } else {
            None
        };
        let today = if matches!(path.try_exists(), Ok(false)) {
            None
        } else {
            Some(Kept::at(&path).map_err(refused)?)
        };
        let mut came = Came::default();
        for door in &DOORS {
            came.reading(door, config);
        }
        Ok(Self {
            _held: held,
            correcting: Arc::new(Correcting {
                config: config.to_path_buf(),
                today,
                now,
                came: Mutex::new(came),
            }),
        })
    }

    /// Correct the copy of the configuration directory among `staged` before it is switched, each
    /// directory named with where its copy is.
    ///
    /// # Errors
    ///
    /// A fault where a staged file of keys could not be read or written.
    pub(super) fn staged(&self, staged: &[(PathBuf, PathBuf)]) -> Result<(), Fault> {
        self.correcting.staged(staged)
    }

    /// Each key the correcting of the copy found standing in it though it was revoked before the
    /// restore, and each claim it held uncollected.
    pub(super) fn revoked(&self) -> (Vec<Record>, Vec<Record>) {
        let came = self.correcting.came();
        (came.again, came.claims)
    }

    /// Read what stands in the configuration directory once the copy is in place, and journal
    /// and tell of what the restore revoked, in the `journal` that stands then.
    ///
    /// # Errors
    ///
    /// Where the file of keys could not be read.
    pub(super) async fn landed(&self, ctx: &Ctx, journal: &Path) -> Result<Landed, Box<Problem>> {
        let correcting = &self.correcting;
        let refused = |why: Unkept| Box::new(crate::keys::run::unkept(why));
        let kept = Kept::at(&correcting.config.join(FILE)).map_err(refused)?;
        let mut came = correcting.came();
        came.again.retain(|record| kept.has_revoked(record));
        came.claims.retain(|record| kept.has_revoked(record));
        let revoked = (came.again.as_slice(), came.claims.as_slice());
        let unjournaled = crate::keys::run::restored(ctx, journal, revoked)
            .await
            .err();
        let again = if correcting.today.is_some() {
            Vec::new()
        } else {
            kept.keys
                .iter()
                .filter(|record| !record.is_revoked())
                .map(|record| Again {
                    name: record.name.clone(),
                    revoke: format!("lemonfiber key revoke {}", record.name),
                })
                .collect()
        };
        Ok(Landed {
            again,
            claims: came.claims.into_iter().map(|record| record.name).collect(),
            settled: Settled::dropped(ctx, came.dropped.into_iter().collect(), came.unread).await,
            unjournaled,
        })
    }
}

/// What the keys came to once a restore landed.
#[derive(Debug, Clone, Default)]
pub(super) struct Landed {
    /// Each key that opens what it opened again.
    pub(super) again: Vec<Again>,
    /// Each claim the backup held uncollected, which the restore revoked, by name.
    pub(super) claims: Vec<String>,
    /// What became of the keys the core made its services.
    pub(super) settled: Settled,
    /// Why the journal does not name what the restore revoked, where it could not be written.
    pub(super) unjournaled: Option<Box<Problem>>,
}

/// `problem`, which a restore that had overwritten something ended with, saying what became of
/// the keys all the same.
pub(super) fn amended(
    mut problem: Box<Problem>,
    landed: &Result<Landed, Box<Problem>>,
) -> Box<Problem> {
    let mut saying: Vec<String> = problem.detail.take().into_iter().collect();
    match landed {
        Err(why) => saying.push(format!("{UNSETTLED}: {}", why.summary)),
        Ok(landed) => {
            saying.extend(landed.settled.said());
            if !landed.claims.is_empty() {
                saying.push(format!(
                    "claims waiting to be collected were revoked, so mint new ones: {}",
                    landed.claims.join(", ")
                ));
            }
            if let Some(why) = &landed.unjournaled {
                saying.push(format!(
                    "the journal does not name the keys this restore revoked: {}",
                    why.summary
                ));
            }
        }
    }
    if !saying.is_empty() {
        problem.detail = Some(saying.join("; "));
    }
    problem
}

/// What is said where it cannot be told that every key taken away stays so.
const UNSETTLED: &str = "a key that was revoked or dropped before the restore may work again";

impl Correcting {
    /// Correct the staged copy of the configuration directory among `staged`, where one is, and
    /// leave out of it every file a hold is taken on.
    ///
    /// # Errors
    ///
    /// A fault where a staged file of keys could not be read or written.
    fn staged(&self, staged: &[(PathBuf, PathBuf)]) -> Result<(), Fault> {
        let Some((_, copy)) = staged.iter().find(|(target, _)| *target == self.config) else {
            return Ok(());
        };
        if !copy.is_dir() {
            return Ok(());
        }
        unlocked(copy).map_err(|why| Fault::new(format!("{}: {why}", copy.display())))?;
        self.corrected(copy)
            .map_err(|why| Fault::new(crate::keys::run::unkept(why).summary))
    }

    /// Correct the files of keys in `dir`: each key revoked before the restore is revoked, each
    /// claim the backup holds uncollected too, and neither file of the core's own keys holds one.
    fn corrected(&self, dir: &Path) -> Result<(), Unkept> {
        let path = dir.join(FILE);
        if !matches!(path.try_exists(), Ok(false)) {
            let today = self.today.clone().unwrap_or_default();
            let revived = Kept::at(&path)?.restored_over(today, self.now);
            revived.kept.keep(&path)?;
            self.noted(|came| {
                came.again.extend(revived.again);
                came.claims.extend(revived.claims);
            });
        }
        for door in &DOORS {
            let there = |dir: &Path| !matches!(dir.join(door.file).try_exists(), Ok(false));
            if there(dir) || there(&self.config) {
                self.noted(|came| came.reading(door, dir));
                (door.emptied)(&dir.join(door.file)).map_err(Unkept::NotWritten)?;
            }
        }
        Ok(())
    }

    /// Note `what` of the correcting.
    fn noted(&self, what: impl FnOnce(&mut Came)) {
        what(&mut self.came.lock().unwrap_or_else(PoisonError::into_inner));
    }

    /// What the correcting came to so far.
    fn came(&self) -> Came {
        self.came
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// A file of the keys the core makes its services.
struct Door {
    /// What it is called.
    file: &'static str,
    /// What its keys open.
    opens: Opens,
    /// The services it holds one of.
    keyed: fn(&Path) -> Result<BTreeMap<String, String>, Failure>,
    /// What empties it.
    emptied: fn(&Path) -> Result<(), Failure>,
}

/// Each file of the keys the core makes its services.
const DOORS: [Door; 2] = [
    Door {
        file: crate::config::paths::NOTIFY_EVENTS,
        opens: Opens::Events,
        keyed: crate::notify::events::keyed_at,
        emptied: crate::notify::events::emptied,
    },
    Door {
        file: crate::config::paths::METRICS_RENDERER,
        opens: Opens::Metrics,
        keyed: crate::automations::renderer_keyed_at,
        emptied: crate::automations::renderer_emptied,
    },
];

/// Take every file a hold is taken on out of `copy`, those of the runs among them: one of
/// today's is held open while the restore runs, and putting another in its place would let two
/// hold it at once.
fn unlocked(copy: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(copy)? {
        let path = entry?.path();
        if crate::config::held::holds(&path) {
            std::fs::remove_file(&path)?;
        }
    }
    let runs = copy.join(crate::config::paths::RUN_LOCKS);
    if runs.is_dir() {
        std::fs::remove_dir_all(runs)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
