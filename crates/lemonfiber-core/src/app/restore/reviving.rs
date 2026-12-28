//! What a restore does with the keys a backup would bring back: none that was taken away since
//! opens anything after it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::app::Ctx;
use crate::archive::{Fault, Ready};
use crate::config::paths::Paths;
use crate::config::store::Failure;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::keys::{Held, Kept, Unkept, FILE};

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

/// What a restore of `targets` over `paths` corrects its keys by, where it replaces lemonfiber's
/// own configuration, and what runs once its archive is staged: that correction, then `ready`.
///
/// # Errors
///
/// Where the keys cannot be held, or the record of them is there and cannot be read.
pub(super) async fn standing(
    ctx: &Ctx,
    paths: &Paths,
    targets: &[(String, PathBuf)],
    ready: Ready,
) -> Result<(Option<Standing>, Ready), Box<Problem>> {
    let config = paths.config_dir();
    if !targets.iter().any(|(_, target)| target == config) {
        return Ok((None, ready));
    }
    let standing = Standing::taken(config, ctx.stamp()).await?;
    let correcting = Arc::clone(&standing.correcting);
    let ready: Ready = Box::new(move |staged| {
        correcting.staged(staged)?;
        ready(staged)
    });
    Ok((Some(standing), ready))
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
        Ok(Self {
            _held: held,
            correcting: Arc::new(Correcting {
                config: config.to_path_buf(),
                today,
                now,
            }),
        })
    }

    /// Correct what stands in the configuration directory once something of it was replaced.
    ///
    /// # Errors
    ///
    /// Where a file of keys could not be read or written.
    pub(super) fn landed(&self) -> Result<Landed, Box<Problem>> {
        let correcting = &self.correcting;
        let reseeding = correcting
            .corrected(&correcting.config)
            .map_err(|why| Box::new(crate::keys::run::unkept(why)))?;
        let kept = Kept::at(&correcting.config.join(FILE)).unwrap_or_default();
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
        Ok(Landed { again, reseeding })
    }
}

/// What the keys came to once a restore landed.
#[derive(Debug, Default)]
pub(super) struct Landed {
    /// Each key that opens what it opened again.
    pub(super) again: Vec<Again>,
    /// Whether the services' own keys were dropped, which only a seed makes again.
    pub(super) reseeding: bool,
}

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
            .map(drop)
            .map_err(|why| Fault::new(crate::keys::run::unkept(why).summary))
    }

    /// Correct the files of keys in `dir`: each key revoked before the restore is revoked, and
    /// neither file of the core's own keys holds one. Answers whether a file of those was there.
    fn corrected(&self, dir: &Path) -> Result<bool, Unkept> {
        let path = dir.join(FILE);
        if !matches!(path.try_exists(), Ok(false)) {
            let today = self.today.clone().unwrap_or_default();
            Kept::at(&path)?
                .restored_over(today, self.now)
                .keep(&path)?;
        }
        let mut dropped = false;
        for (name, emptied) in EMPTYING {
            let there = |dir: &Path| !matches!(dir.join(name).try_exists(), Ok(false));
            if there(dir) || there(&self.config) {
                emptied(&dir.join(name)).map_err(Unkept::NotWritten)?;
                dropped = true;
            }
        }
        Ok(dropped)
    }
}

/// Each file of the keys the core makes its services, and what empties it.
const EMPTYING: [(&str, fn(&Path) -> Result<(), Failure>); 2] = [
    (
        crate::config::paths::NOTIFY_EVENTS,
        crate::notify::events::emptied,
    ),
    (
        crate::config::paths::METRICS_RENDERER,
        crate::automations::renderer_emptied,
    ),
];

/// Take every file a hold is taken on out of `copy`: one of today's is held open while the
/// restore runs, and putting another in its place would let two hold it at once.
fn unlocked(copy: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(copy)? {
        let path = entry?.path();
        if crate::config::held::holds(&path) {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
