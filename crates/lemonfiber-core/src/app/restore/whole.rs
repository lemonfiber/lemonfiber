//! One restore, all of it or none: the record written before its first rename and taken away
//! after its last step, and what the next command makes of one that was cut off.
//!
//! | Cut off | What the next command finds | What it does |
//! |---------|-----------------------------|--------------|
//! | while the copy is made | no record | nothing: a restore clears the copy |
//! | from the record to the last rename | the record, switching | puts everything back |
//! | after the last rename | the record, switched | does what is left to do |
//! | after the last step | no record | nothing |

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app::hosting::renewing;
use crate::app::plugins::aside::{overtaken, SetAside};
use crate::app::plugins::conformance;
use crate::app::rehearsal::Rehearsal;
use crate::app::{engine, scheduled, Command, Ctx};
use crate::archive::Archiving;
use crate::config::paths::Paths;
use crate::error::{Diagnose as _, Problem};
use crate::held::switching::{returned, settled, switch, Before, Place, Unswitched};
use crate::ports::docker::Writing;
use crate::seed::run::owning::Replaced;
use crate::{device_keys, keys};
use lemonfiber_platform::fs::{sync_everything, write_owner_only};

use super::copy::emptied;
use super::household::Leaving;
use super::owing;
use super::refusals::{astray, not_switched, still_written, unmended, unrestored};
use super::refused::Refused;
use super::{awaiting, RESTORE};

/// How far a restore had come when its record was last written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Stage {
    /// Renames were being made.
    Switching,
    /// Every one was made.
    Switched,
}

/// The record of a restore under way.
#[derive(Debug, Serialize, Deserialize)]
struct Record {
    stage: Stage,
    /// Each place it switches, as it was before.
    before: Vec<Before>,
    /// The record of who holds each part as it was before the restore wrote over it, where it
    /// did.
    forgot: Option<Replaced>,
    /// Whether it puts back the whole stack.
    is_whole: bool,
    /// What stops working once the copy is in place, which is journaled and told of after.
    revoked: Revoked,
    /// Whom the accounts it brings back may not let in, where it brings any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    household: Option<Leaving>,
}

/// What the copy a restore puts in place holds as revoked and stood until then.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Revoked {
    /// Each device key.
    pub(super) devices: Vec<device_keys::Record>,
    /// Each key the backup held as standing that was revoked before the restore.
    pub(super) again: Vec<keys::Record>,
    /// Each claim the backup held uncollected.
    pub(super) claims: Vec<keys::Record>,
}

/// A restore whose every rename is made, and whose record still stands.
pub(super) struct Landed {
    record: PathBuf,
    places: Vec<Place>,
    /// What stopped working with it.
    pub(super) revoked: Revoked,
}

/// Put the copy staged at each of `places` in its place, or leave all of them as they were.
///
/// # Errors
///
/// Returns the refusal, and whether anything is left where it does not belong.
pub(super) fn switched(
    paths: &Paths,
    places: Vec<Place>,
    forgot: Option<Replaced>,
    is_whole: bool,
    (revoked, household): (Revoked, Option<Leaving>),
) -> Result<Landed, Refused> {
    let at = paths.restoring();
    let mut record = Record {
        stage: Stage::Switching,
        before: places.iter().map(Before::of).collect(),
        forgot,
        is_whole,
        revoked,
        household,
    };
    if let Err(why) = record.written(&at) {
        return Err(record.undone(&at, not_switched(&at, &why)));
    }
    if let Some(Err(why)) = record.household.as_ref().map(Leaving::owed) {
        return Err(record.undone(&at, *why));
    }
    sync_everything();
    let switched = switch(places.clone()).map_err(|refused| record.unplaced(&at, &refused))?;
    sync_everything();
    record.stage = Stage::Switched;
    if let Err(why) = record.written(&at) {
        let astray = switched.back();
        let refused = Unswitched {
            at: at.clone(),
            why,
            astray,
        };
        return Err(record.unplaced(&at, &refused));
    }
    Ok(Landed {
        record: at,
        places,
        revoked: record.revoked,
    })
}

/// Hold that no container that is not stopped may write a mount point of `places`, whoever
/// started it, and that none of the stack's own runs where one is among them.
///
/// # Errors
///
/// Returns the refusal, with nothing moved.
pub(super) async fn unwritten(ctx: &Ctx, places: &[Place]) -> Result<(), Box<Problem>> {
    let is_ours = |one: &Writing| one.project == ctx.settings.project;
    let engine = ctx.seams.trees.as_ref();
    let held = crate::held::still::unwritten(engine, places, is_ours).await;
    held.map_err(|why| Box::new(still_written(&why)))
}

impl Landed {
    /// Let go of what was replaced and delete it with `discarded`, and answer what still stands.
    /// The restore is over: its record goes, once that of every switch inside a directory has. What
    /// it replaced inside a mount point something may write by now is left there and answered.
    pub(super) async fn settled(self, ctx: &Ctx, mut discarded: Vec<PathBuf>) -> Vec<PathBuf> {
        let is_over = self.places.iter().all(|place| place.ended().is_ok());
        let is_still = unwritten(ctx, &self.places).await.is_ok();
        let (places, written): (Vec<Place>, Vec<Place>) = self
            .places
            .into_iter()
            .partition(|place| is_still || !place.is_mounted());
        let mut standing: Vec<PathBuf> = written.iter().map(Place::replaced).collect();
        match settled(&places, ctx.stamp().seconds()) {
            Ok(let_go) => discarded.extend(let_go),
            Err(_) => standing.extend(places.iter().map(Place::replaced)),
        }
        standing.retain(|path| path.symlink_metadata().is_ok());
        standing.extend(emptied(ctx, discarded).await);
        if is_over {
            let _ = std::fs::remove_file(&self.record);
        }
        standing
    }
}

impl Record {
    /// Write this record at `at`, whole and flushed.
    fn written(&self, at: &Path) -> std::io::Result<()> {
        at.parent()
            .map_or(Ok(()), |above| {
                lemonfiber_platform::fs::private_directory(above, true)
            })
            .and_then(|()| write_owner_only(at, &serde_json::to_vec(self)?))
    }

    /// The refusal of a restore whose copy did not all take its place, as `refused` says. Where
    /// something lies where it does not belong this record stays, for the next command to put
    /// it back by.
    fn unplaced(&self, at: &Path, refused: &Unswitched) -> Refused {
        if refused.astray.is_empty() {
            return self.undone(at, not_switched(&refused.at, &refused.why));
        }
        Refused {
            problem: Box::new(astray(&refused.at, &refused.why, &refused.astray)),
            overwrote: true,
        }
    }

    /// The refusal `problem` of a restore that replaced nothing: who holds each part is
    /// recorded again as it was, nobody is owed to be kept out for it, and this record goes.
    fn undone(&self, at: &Path, problem: Problem) -> Refused {
        if let Some(household) = &self.household {
            household.returned();
        }
        let _ = std::fs::remove_file(at);
        match self.forgot.as_ref().map(Replaced::undone) {
            Some(Err(failure)) => Box::new(unrestored(&failure.problem())).into(),
            _ => Box::new(problem).into(),
        }
    }

    /// The record at `at`, where a restore was cut off.
    fn read(at: &Path) -> std::io::Result<Option<Self>> {
        match std::fs::read(at) {
            Ok(text) => Ok(Some(serde_json::from_slice(&text)?)),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(why),
        }
    }
}

/// What a restore still owes once it has landed: each of `devices` it revoked journaled and
/// told of, what the first start after it settles written down, and, where it `is_whole`, what an
/// update that was cut off kept moved away and nothing held any more against a plugin, whose
/// version is the backup's now.
///
/// # Errors
///
/// Returns the refusal where one of them failed, each having been tried.
pub(super) async fn followed(
    ctx: &Ctx,
    archives: &Archiving,
    is_whole: bool,
    devices: &[device_keys::Record],
) -> Result<Vec<SetAside>, Box<Problem>> {
    let revoked = device_keys::run::restored(ctx, devices).await;
    let owed = owing::incurred(ctx, &archives.paths);
    let mut set_aside = Vec::new();
    awaiting::landed(ctx, is_whole);
    if is_whole {
        conformance::forgotten(ctx);
        set_aside = overtaken(ctx)?;
    }
    revoked?;
    owed?;
    Ok(set_aside)
}

/// Settle a restore that was cut off before `command` is carried out, or say that one was where
/// `command` changes nothing. A command that only stops services goes ahead either way.
///
/// # Errors
///
/// Returns the refusal where it could not be settled.
pub(crate) async fn mended(command: &Command, ctx: &Ctx) -> Result<(), Box<Problem>> {
    let Some(archives) = ctx.archives.as_ref() else {
        return Ok(());
    };
    if !archives.paths.restoring().exists() {
        return Ok(());
    }
    if ctx.dry_run || command.asked().rehearsal == Rehearsal::Reads {
        ctx.narrator.say(STANDING).await;
        return Ok(());
    }
    let claim = engine::claimed(ctx, RESTORE).await?;
    let mended = match scheduled::rested(ctx, &claim, RESTORE, None).await {
        Ok(_rested) => put_right(ctx, archives).await,
        Err(why) => Err(why),
    };
    engine::released(claim).await;
    match mended {
        Err(why) if matches!(command, Command::Down(_) | Command::Halt(_)) => {
            ctx.narrator.say(&why.summary).await;
            Ok(())
        }
        mended => mended,
    }
}

/// Settle the restore the record of `archives` tells of, with the stack held.
async fn put_right(ctx: &Ctx, archives: &Archiving) -> Result<(), Box<Problem>> {
    let at = archives.paths.restoring();
    let refused = |why: &std::io::Error| Box::new(unmended(&at, why));
    let Some(record) = Record::read(&at).map_err(|why| refused(&why))? else {
        return Ok(());
    };
    let places: Vec<Place> = record.before.iter().map(|one| one.place.clone()).collect();
    unwritten(ctx, &places).await?;
    let time = ctx.stamp().seconds();
    if record.stage == Stage::Switching {
        let discarded = returned(&record.before, time).map_err(|why| refused(&why))?;
        let forgot = record.forgot.as_ref().map(Replaced::undone);
        awaiting::returned(ctx);
        if let Some(household) = &record.household {
            household.returned();
        }
        let _ = std::fs::remove_file(&at);
        emptied(ctx, discarded).await;
        ctx.narrator.say(RETURNED).await;
        return match forgot {
            Some(Err(failure)) => Err(Box::new(unrestored(&failure.problem()))),
            _ => Ok(()),
        };
    }
    let landed = Landed {
        record: at,
        places,
        revoked: record.revoked,
    };
    let Revoked {
        devices,
        again,
        claims,
    } = &landed.revoked;
    let journal = archives.paths.journal();
    let told = keys::run::restored(ctx, &journal, (again.as_slice(), claims.as_slice())).await;
    let owed = followed(ctx, archives, record.is_whole, devices).await;
    landed.settled(ctx, Vec::new()).await;
    ctx.narrator.say(FINISHED).await;
    if record.is_whole {
        for one in renewing::standing_on(ctx).await {
            let said = format!(
                "{} still runs as it did before it: {}",
                one.name, one.command
            );
            ctx.narrator.say(&said).await;
        }
    }
    owed.map(|_| ()).and(told)
}

/// What is said where a command that changes nothing finds a restore that was cut off.
const STANDING: &str = "A restore was cut off, so what stands here may be half of it. The next \
                        command that changes something settles it first.";

/// What is said where everything was put back.
const RETURNED: &str = "A restore was cut off before all of it was in place, so everything is as \
                        it was before it. Restore again to have the backup back.";

/// What is said where only the last steps were left.
const FINISHED: &str = "A restore was cut off once all of it was in place, and its last steps \
                        are done now.";

#[cfg(test)]
mod tests;
