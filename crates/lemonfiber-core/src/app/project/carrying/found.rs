//! The volumes nobody named that no container points to, and those on record whose files are
//! not in what the service has in their place.

use std::path::PathBuf;

use super::recorded::Had;
use super::{Recorded, beside};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::model::{Adrift, Outside};
use crate::nameless::{Volume, files, holds_files, weighed};
use crate::ports::docker::Owner;

/// Whose a volume no container has is read as.
const ADRIFT: &str = "adrift";

/// Take each volume the operator was told of that the engine keeps no longer off the record;
/// where that cannot be done, it stays for the next act.
pub(super) async fn forgotten(ctx: &Ctx) {
    let mut record = Recorded::read(ctx).unwrap_or_default();
    let told: Vec<(String, String)> = record
        .told()
        .map(|(one, _)| (one.service.clone(), one.volume.clone()))
        .collect();
    for (service, volume) in told {
        if matches!(ctx.seams.engine_volumes.kept(&volume).await, Ok(false)) {
            let _ = record.done(ctx, &service, &volume);
        }
    }
}

/// Each volume the operator was told held files that are not in what the service has in its
/// place, with when it was looked into, for as long as the engine keeps it; none of them read.
///
/// # Errors
///
/// Why the record cannot be read, or the engine does not say whether it keeps one.
pub(crate) async fn told(ctx: &Ctx) -> Result<Vec<(Outside, Instant)>, String> {
    let record = Recorded::read(ctx).map_err(|why| why.summary)?;
    let mut told = Vec::new();
    for (one, told_of) in record.told() {
        let to = &told_of.to;
        let kept = ctx.seams.engine_volumes.kept(&one.volume).await;
        if kept.map_err(|failure| failure.to_string())? {
            let outside = Outside {
                service: one.service.clone(),
                volume: one.volume.clone(),
                to: to.clone(),
                beside: beside(ctx, &one.service, (&one.at, to)),
            };
            told.push((outside, told_of.looked));
        }
    }
    Ok(told)
}

/// A volume on record that no container has any more, and that the operator was not told of.
pub(crate) struct Unseen {
    /// The service whose it was.
    pub(crate) service: String,
    /// The volume.
    pub(crate) volume: String,
    /// The path its container had it at.
    pub(crate) at: String,
    /// The command that copies its files out, where a directory can be named for them.
    pub(crate) copying: String,
}

/// Each volume on record that holds files, that no container has any more, and that the operator
/// was not told of.
///
/// # Errors
///
/// Why that cannot be told.
pub(crate) async fn unseen(ctx: &Ctx) -> Result<Vec<Unseen>, String> {
    let record = Recorded::read(ctx).map_err(|why| why.summary)?;
    let mut untold: Vec<Had> = record.every().cloned().collect();
    untold.retain(|one| one.told.is_none());
    if untold.is_empty() {
        return Ok(Vec::new());
    }
    let volumes = ctx.seams.engine_volumes.as_ref();
    let adrift = volumes.adrift().await.map_err(|why| why.to_string())?;
    let mut found = Vec::new();
    untold.retain(|one| adrift.contains(&one.volume));
    for one in untold {
        let owner = Owner {
            project: ctx.settings.project.clone(),
            service: one.service.clone(),
        };
        let volume = Volume {
            engine: volumes,
            name: &one.volume,
        };
        if holds_files(&volume, &owner)
            .await
            .map_err(|why| why.to_string())?
        {
            let outside = Outside {
                service: one.service.clone(),
                volume: one.volume.clone(),
                to: String::new(),
                beside: beside(ctx, &one.service, (&one.at, "")),
            };
            found.push(Unseen {
                copying: outside.copying(),
                service: outside.service,
                volume: outside.volume,
                at: one.at.clone(),
            });
        }
    }
    Ok(found)
}

/// Each volume nobody named that no container has and no record tells of, none of them read.
///
/// # Errors
///
/// Why that cannot be told: the engine does not say which there are, or the record cannot be read.
pub(crate) async fn unrecorded(ctx: &Ctx) -> Result<Vec<String>, String> {
    let record = Recorded::read(ctx).map_err(|why| why.summary)?;
    let found = ctx.seams.engine_volumes.adrift().await;
    let mut found = found.map_err(|failure| failure.to_string())?;
    found.retain(|name| !record.has(name));
    Ok(found)
}

/// Each volume nobody named that holds files, that no container has and no record tells of,
/// where one of `empty`, the directories people put things in, may be the place of its files:
/// none where there is no such directory. Where they cannot be told, or one cannot be read, that is
/// said.
pub(crate) async fn adrift(ctx: &Ctx, empty: &[PathBuf]) -> Vec<Adrift> {
    if empty.is_empty() {
        return Vec::new();
    }
    let volumes = ctx.seams.engine_volumes.as_ref();
    let owner = Owner {
        project: ctx.settings.project.clone(),
        service: ADRIFT.to_owned(),
    };
    let mut found = Vec::new();
    let names = match unrecorded(ctx).await {
        Ok(names) => names,
        Err(why) => {
            let unread = "whether a Docker volume no container has holds files that belong here \
                          could not be read";
            ctx.narrator.say(&format!("{unread}: {why}")).await;
            return found;
        }
    };
    for name in names {
        let volume = Volume {
            engine: volumes,
            name: &name,
        };
        let holds = match weighed(&volume, &owner).await {
            Ok(holds) => holds,
            Err(why) => {
                let unread = "which no container has, could not be looked into, so whether it \
                              holds files is not known";
                let said = format!("the Docker volume {name}, {unread}: {why}");
                ctx.narrator.say(&said).await;
                continue;
            }
        };
        if files(&holds.taken) > 0 {
            found.push(Adrift {
                files: files(&holds.taken),
                bytes: holds.taken.bytes(),
                empty: empty.iter().map(|at| at.display().to_string()).collect(),
                volume: name,
            });
        }
    }
    found
}
