//! The program that holds a service back until the network it runs in is closed: put in place
//! before a start writes a project holding such a service, and taken away once nothing runs it.
//!
//! The engine fills a volume of its own from the fence image, named after that image's digest,
//! and the image itself then says whether the volume holds its very program. One that does not
//! is taken away and filled again, so no service starts with half a program. How each such
//! service's image starts is asked of the engine too, and whether a link of the image leads
//! what is mounted in the service over that program; both are kept by the image, whose digest
//! answers the same for good.

use std::collections::{BTreeMap, BTreeSet};

use serde::de::DeserializeOwned;

use super::super::Ctx;
use super::fencing::{engine, kept, kept_each};
use crate::fence::asking::{ran, unanswered, MEMORY};
use crate::fence::{
    Looked, Program, LYING_HELD, PROGRAM, PROGRAM_HELD, STARTS_HELD, VOLUME, WAITING_IN,
};
use crate::ports::docker::Start;
use crate::ports::program::{Bound, Ended, Joined, Source};

/// Each image a waiting service runs, with each path something is mounted at in it.
type Mounting = BTreeMap<String, BTreeSet<String>>;

/// What the engine is asked when it is asked for the waiting program.
const ASKING: &str = "whether the program that waits for a closed network is in place";

/// The exit the fence image answers a command it does not know with.
const UNKNOWN: i64 = 2;

/// Put the program of the fence `image` in place, and have the engine say how each of
/// `images` starts and where what is mounted in it, at the paths beside it, comes to lie;
/// keep each answer where the project reads it, and say why one is not, where it is not. A
/// rehearsal asks and keeps nothing, and so does a project with no such service.
pub(super) async fn readied(ctx: &Ctx, images: &Mounting, image: Option<&str>) -> Option<String> {
    if ctx.dry_run || images.is_empty() {
        return None;
    }
    let image = image?;
    let directory = super::directory(ctx)?;
    let stands = placed(ctx, image).await;
    let shown = match &stands {
        Ok(()) => Program::Held,
        Err(Unplaced::Outdated) => Program::Outdated,
        Err(Unplaced::Unshown(_)) => Program::Unshown,
    };
    let unkept = kept(&directory.join(PROGRAM_HELD), &shown.kept(image)).err();
    let told = asked(ctx, images).await;
    let unwritten = kept_each(&directory.join(STARTS_HELD), &told.starts)
        .and(kept_each(&directory.join(LYING_HELD), &told.lying))
        .err();
    stands
        .err()
        .map(Unplaced::why)
        .or(unkept)
        .or(told.unread)
        .or(unwritten)
}

/// The volume holding the fence's own program, filled where it was not yet.
///
/// # Errors
///
/// Why it does not hold it.
pub(crate) async fn volume(ctx: &Ctx) -> Result<Source, String> {
    let image = lemonfiber_bundled::FENCE.ok_or("this lemonfiber pins no fence image")?;
    placed(ctx, image).await.map_err(Unplaced::why)?;
    crate::fence::volume(&ctx.settings.project, image)
        .map(|name| Source::Volume {
            name,
            project: ctx.settings.project.clone(),
            declared: VOLUME.to_owned(),
        })
        .ok_or_else(|| format!("{image} is pinned by no digest a volume can be named after"))
}

/// Why the waiting program does not stand in its volume.
enum Unplaced {
    /// The fence image has no such program.
    Outdated,
    /// It was not shown to, for this reason.
    Unshown(String),
}

impl Unplaced {
    /// Why, in words.
    fn why(self) -> String {
        match self {
            Self::Outdated => "the fence image this lemonfiber runs is too old to hold a \
                               service back until its network is closed; lemonfiber update self \
                               brings a newer one"
                .to_owned(),
            Self::Unshown(why) => why,
        }
    }
}

/// Have the volume of the fence `image` hold its program, filling it again once where it does
/// not.
///
/// # Errors
///
/// Why it still does not.
async fn placed(ctx: &Ctx, image: &str) -> Result<(), Unplaced> {
    let name = crate::fence::volume(&ctx.settings.project, image).ok_or_else(|| {
        Unplaced::Unshown(format!(
            "{image} is pinned by no digest a volume can be named after"
        ))
    })?;
    match holds(ctx, image, &name).await {
        Err(Unplaced::Unshown(_)) => {}
        settled => return settled,
    }
    if matches!(ctx.seams.engine_volumes.kept(&name).await, Ok(true)) {
        ctx.seams
            .engine_volumes
            .removed(&name)
            .await
            .map_err(|why| {
                Unplaced::Unshown(format!(
                    "{name} holds another program and could not go: {why}"
                ))
            })?;
    }
    holds(ctx, image, &name).await
}

/// Whether the volume `name`, made and filled from `image` where the engine keeps none, holds
/// that image's program.
///
/// # Errors
///
/// Why it does not, or was not shown to.
async fn holds(ctx: &Ctx, image: &str, name: &str) -> Result<(), Unplaced> {
    let bound = Bound {
        source: Source::Volume {
            name: name.to_owned(),
            project: ctx.settings.project.clone(),
            declared: VOLUME.to_owned(),
        },
        target: WAITING_IN.to_owned(),
        read_only: true,
    };
    let ran = ran(
        engine(ctx),
        image,
        &[PROGRAM],
        (Joined::Nothing, Some(bound)),
        (&[], MEMORY),
        ASKING,
    )
    .await
    .map_err(Unplaced::Unshown)?;
    let said = String::from_utf8_lossy(&ran.stdout);
    match ran.ended {
        Ended::Exited(0) if crate::fence::holds(&said) => Ok(()),
        Ended::Exited(UNKNOWN) => Err(Unplaced::Outdated),
        Ended::Exited(_) => Err(Unplaced::Unshown(format!(
            "asked {ASKING}, the engine answered {:?}",
            said.trim()
        ))),
        ended @ Ended::Overran => Err(Unplaced::Unshown(unanswered(ended, ASKING))),
    }
}

/// What the engine said of the images waiting services run.
struct Told {
    /// How each starts.
    starts: BTreeMap<String, Start>,
    /// Where what is mounted in each comes to lie.
    lying: BTreeMap<String, Looked>,
    /// Why one is not known, where one is not.
    unread: Option<String>,
}

/// How each of `images` starts and where what is mounted in it comes to lie, as it was kept
/// or as the engine answers now.
async fn asked(ctx: &Ctx, images: &Mounting) -> Told {
    let mut told = Told {
        starts: starts(ctx),
        lying: lying(ctx),
        unread: None,
    };
    told.starts.retain(|image, _| images.contains_key(image));
    told.lying
        .retain(|image, looked| images.get(image).is_some_and(|paths| looked.answers(paths)));
    for (image, paths) in images {
        if told.starts.contains_key(image) && told.lying.contains_key(image) {
            continue;
        }
        let answered = match started(ctx, image).await {
            Ok(start) => {
                told.starts.insert(image.clone(), start);
                looked(ctx, image, paths).await
            }
            Err(why) => Err(why),
        };
        match answered {
            Ok(looked) => {
                told.lying.insert(image.clone(), looked);
            }
            Err(why) => {
                told.unread.get_or_insert(why);
            }
        }
    }
    told
}

/// How `image` starts, fetched first where the engine holds none and it may be.
///
/// # Errors
///
/// Why it is not known.
pub(crate) async fn started(ctx: &Ctx, image: &str) -> Result<Start, String> {
    let pull = ctx.fetching().is_some();
    let why = match ctx.seams.images.started(image, pull).await {
        Ok(Some(start)) if !start.is_empty() => return Ok(start),
        Ok(Some(_)) => "its image names nothing to run".to_owned(),
        Ok(None) => "the engine holds no such image".to_owned(),
        Err(why) => why.to_string(),
    };
    Err(format!("how {image} starts is not known: {why}"))
}

/// Where what is mounted at each of `paths` in `image` comes to lie, and the folder of the
/// waiting program with them.
///
/// # Errors
///
/// Why it is not known.
async fn looked(ctx: &Ctx, image: &str, paths: &BTreeSet<String>) -> Result<Looked, String> {
    let asked: Vec<String> = std::iter::once(WAITING_IN.to_owned())
        .chain(paths.iter().cloned())
        .collect();
    ctx.seams
        .images
        .lying(image, &asked)
        .await
        .map(|lying| Looked::at(paths.clone(), lying))
        .map_err(|why| format!("where what is mounted in {image} comes to lie is not known: {why}"))
}

/// How each image a waiting service runs starts, as the engine last answered.
pub(crate) fn starts(ctx: &Ctx) -> BTreeMap<String, Start> {
    answered(ctx, STARTS_HELD)
}

/// Where what is mounted in each such image comes to lie, as the engine last answered.
pub(crate) fn lying(ctx: &Ctx) -> BTreeMap<String, Looked> {
    answered(ctx, LYING_HELD)
}

/// What the file `named` of the project keeps, by image.
fn answered<Told: DeserializeOwned>(ctx: &Ctx, named: &str) -> BTreeMap<String, Told> {
    super::held_as(ctx, named)
        .and_then(|held| serde_json::from_str(&held).ok())
        .unwrap_or_default()
}

/// What the engine last showed of the program of the fence this build pins.
pub(crate) fn shown(ctx: &Ctx) -> Program {
    super::held_as(ctx, PROGRAM_HELD)
        .map(|held| Program::read(&held, lemonfiber_bundled::FENCE))
        .unwrap_or_default()
}

/// Take away each volume of an earlier fence's program that no container holds any more. One
/// still held stays, and the next start asks again.
pub(crate) async fn unused(ctx: &Ctx) {
    let ours = lemonfiber_bundled::FENCE
        .and_then(|image| crate::fence::volume(&ctx.settings.project, image));
    emptied(ctx, ours.as_deref()).await;
}

/// Take away every volume holding a waiting program, as nothing of the project runs any more.
pub(crate) async fn taken_down(ctx: &Ctx) {
    emptied(ctx, None).await;
}

/// Take away each volume holding a waiting program for the project but `ours`, by its name.
async fn emptied(ctx: &Ctx, ours: Option<&str>) {
    let prefix = crate::fence::volumes(&ctx.settings.project);
    let volumes = &ctx.seams.engine_volumes;
    for name in volumes.starting(&prefix).await.unwrap_or_default() {
        if Some(name.as_str()) != ours {
            let _ = volumes.removed(&name).await;
        }
    }
}

#[cfg(test)]
mod tests;
