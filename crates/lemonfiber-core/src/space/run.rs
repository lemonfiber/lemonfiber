//! Gathering what the reckoning is made of, and taking what it offered.
//!
//! Everything read here is read before anything is judged, so that one report
//! describes one moment: a figure taken before a download landed and another taken
//! after would disagree about a disk nobody could see change.
//!
//! The two halves of this command are deliberately unequal. Reading is exhaustive
//! — both volumes, the whole tree, every client and every service queue — and
//! removing is the narrowest thing it can be: only the paths the reading already
//! named as costing nothing, and only when an answer arrives. There is no level of
//! fullness at which the second half runs by itself.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use lemonfiber_contract::capabilities::download::torrent;

use crate::error::codes::space::{ANOTHER_OFFER, NOT_ON_OFFER};
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::ports::service::{Queued, Seeded};
use crate::space::{
    Counting, HALTED, Left, Level, Measured, NOWHERE_TO_MEASURE, Reckoning, Reclaimed, Role, Room,
    Stalled, Survey, Tally, Volume, WALK_REFUSED, reckon,
};

use crate::app::Ctx;
use crate::app::targets::{
    committed_bytes, curator_targets, download_targets, host_fillers, project_directory,
    services_config_dir, torrent_client,
};

/// Where the disk stands, and — where an answer was given — what taking the offer came
/// to, of the categories `only` names where it names any.
///
/// # Errors
///
/// Returns a [`Problem`] where there is no data location to measure, where the stack
/// could not be read, where the data location is there and will not be walked, where the
/// answer names another offer, and where `only` names what this offer does not hold as
/// costing nothing.
pub(crate) async fn space(
    ctx: &Ctx,
    agreement: Option<String>,
    only: &[String],
) -> Result<Reckoning, Box<Problem>> {
    let gathered = measure(ctx).await?;
    let mut reckoned = reckon(&gathered.measured);
    let Some(given) = agreement else {
        return Ok(reckoned);
    };
    // Built again from this reading and compared, so an answer given against one
    // listing is never spent on another.
    if given != reckoned.agreement {
        return Err(Box::new(another_offer(&reckoned.agreement)));
    }
    let categories = reckoned
        .narrowed(only)
        .map_err(|word| Box::new(not_on_offer(word)))?;
    let taking = reckoned.of_categories(&gathered.measured, &categories);
    reckoned.reclaimed = Some(reclaim(ctx, taking).await);
    Ok(reckoned)
}

/// Whether new acquisitions may be started, given where the disk stands.
///
/// The one place a level turns into a refusal, so that every command which brings
/// more content onto the disk refuses in the same words and for the same reading.
///
/// # Errors
///
/// Returns a [`Problem`] where the volume is full.
pub(crate) async fn admits(ctx: &Ctx) -> Result<(), Box<Problem>> {
    // Measured rather than remembered: a disk somebody emptied by hand between two
    // commands is not full any more, and a halt that outlived the condition would
    // be a stack nobody could restart without finding this rule.
    //
    // The volumes and nothing else. What a halt turns on is what is free *now*, and
    // neither a walk of the library nor a client's queue can change that number — so
    // the guard in front of every acquisition costs two readings of the platform,
    // rather than the whole reckoning it would otherwise sit behind.
    //
    // A disk nobody could measure has not been established to be full. Refusing over
    // a reading that could not be taken would stop work on a guess, on exactly the
    // machines least likely to deserve it — one with no data location configured has
    // not filled anything yet.
    let Ok(watched) = watched(ctx, false).await else {
        return Ok(());
    };
    if !Level::worst(watched.volumes.iter().map(|volume| volume.level)).halts() {
        return Ok(());
    }
    Err(Box::new(
        Problem::new(
            HALTED,
            "There is no room left, so nothing new is being fetched",
            "A service that cannot write its database may not merely stop — it can \
             take the file with it, which turns a disk that is full into work that \
             is gone. Fetching more onto it is what this is protecting against.",
            Remedy::new("Free space, then run this again")
                .with_detail("lemonfiber space, then answer the offer it names"),
        )
        .in_state(State::Guided),
    ))
}

/// The volumes measured now, asking no download client: the data location, and where the
/// services keep their own files. None where there is no data location or the stack cannot be
/// read.
pub(crate) async fn volumes(ctx: &Ctx) -> Vec<Volume> {
    watched(ctx, false)
        .await
        .map(|watched| watched.volumes)
        .unwrap_or_default()
}

/// What the disk the services keep their files on says of one that does not start, where so
/// little is left on it that this may be why; nothing where there is room, or it cannot be
/// read.
pub(crate) async fn no_room_to_start(ctx: &Ctx) -> Option<String> {
    volumes(ctx)
        .await
        .into_iter()
        .find(|volume| volume.role == Role::Services && volume.level >= Level::Critical)
        .and_then(|volume| {
            volume.free.map(|free| {
                format!(
                    "only {} is free at {}, where the services keep their own files, and a \
                     service may need more than that to start",
                    crate::bytes::humanize(free),
                    volume.at
                )
            })
        })
}

/// Each volume measured now that is low, fullest first, asking no download client. One that
/// holds both the films and the services' own files is in it once.
pub(crate) async fn low(ctx: &Ctx) -> Vec<Volume> {
    crate::space::low(volumes(ctx).await)
}

/// Whether the data location stands at `critical` or fuller, projecting what the download
/// clients still have to land on it: full, or projected to fill imminently.
///
/// This is C5's `space-critical`: [`Level::Critical`], under `CRITICAL_FLOOR` projected, or
/// [`Level::Exhausted`]; [`Level::Warning`], the doctor's low space, is not imminent.
///
/// A volume nobody could measure has not been established to be critical.
pub(crate) async fn critical(ctx: &Ctx) -> bool {
    watched(ctx, true).await.is_ok_and(|watched| {
        Level::worst(
            watched
                .volumes
                .iter()
                .filter(|volume| volume.role == Role::Data)
                .map(|volume| volume.level),
        ) >= Level::Critical
    })
}

/// Where the engine is on another machine, whose disks this one cannot read.
const ELSEWHERE: &str = "the container engine is on another machine, and it does not say how \
                         much room it has";

/// Where the engine keeps its images inside a virtual machine of its own.
const INSIDE_A_VM: &str = "the container engine keeps its images inside a virtual machine, and \
                           it does not say how much room is left there";

/// Where the engine answers without naming its root directory.
const UNSAID: &str = "the container engine did not say where it keeps its images";

/// Where the engine keeps what an update pulls, measured before the pull.
///
/// # Errors
///
/// Returns a [`Problem`] where that volume is full.
pub(crate) async fn pulled_into(ctx: &Ctx) -> Result<Room, Box<Problem>> {
    let room = room(ctx).await;
    match &room {
        Room::Measured { volume } if volume.level.halts() => Err(Box::new(no_room(volume))),
        Room::Measured { .. } | Room::Unverified { .. } => Ok(room),
    }
}

/// How much room the engine has, where it can be measured without reading a disk the
/// engine does not keep its images on.
async fn room(ctx: &Ctx) -> Room {
    let unverified = |reason: String| Room::Unverified { reason };
    if ctx.settings.docker.is_remote() {
        return unverified(ELSEWHERE.to_owned());
    }
    if ctx.environment != crate::platform::Environment::LinuxNative {
        return unverified(INSIDE_A_VM.to_owned());
    }
    let root = match ctx.seams.images.kept_at().await {
        Ok(Some(root)) => PathBuf::from(root),
        Ok(None) => return unverified(UNSAID.to_owned()),
        Err(failure) => {
            return unverified(format!(
                "the container engine could not be asked where it keeps its images: {failure}"
            ));
        }
    };
    let facts = ctx.seams.filesystem.describe(&root).await;
    let volume = Volume::measured(Role::Images, &root, &facts, 0, ctx.stamp());
    if volume.free.is_none() {
        return unverified(format!(
            "{} could not be read, so how much room it has is unknown",
            root.display()
        ));
    }
    Room::Measured { volume }
}

/// The refusal to pull onto `volume`, which is full.
fn no_room(volume: &Volume) -> Problem {
    Problem::new(
        HALTED,
        "There is no room left where the container engine keeps its images, so nothing is \
         being pulled",
        format!(
            "{} is full. Pulling onto it is refused because {}.",
            volume.at,
            volume.role.costs()
        ),
        Remedy::new("Free space there, then run the update again")
            .with_detail("docker image prune removes images nothing is standing on"),
    )
    .in_state(State::Guided)
}

/// The two volumes, where each of them is, and what the stack they belong to says.
///
/// The stack is carried rather than read again by whatever needs it next: reading
/// it twice in one command would be two parses of one file, and a second reading is
/// a second chance for the two halves of an answer to describe different stacks.
struct Watched {
    /// The data location.
    root: PathBuf,
    /// Where the services keep their own files, or nowhere on a stack that has not
    /// been materialised and so has no project directory to hold them.
    services: Option<PathBuf>,
    /// The project directory the services are reached beneath.
    project: Option<PathBuf>,
    /// The stack as it declares itself.
    stack: lemonfiber_manifest::Manifest,
    /// What the download clients still have to write, zero where nobody asked.
    landing: u64,
    /// Both volumes, in the order they are reported.
    volumes: Vec<Volume>,
}

/// Measure the volumes, and — where `projecting` — ask the clients what is still
/// committed to landing on them.
///
/// The guard in front of an acquisition does not ask, because what it decides turns
/// on what is free now; the reckoning does, because a projection is the whole
/// difference between a warning and a description.
async fn watched(ctx: &Ctx, projecting: bool) -> Result<Watched, Box<Problem>> {
    let Some(root) = ctx.settings.data_root.clone() else {
        return Err(Box::new(nowhere()));
    };
    let stack = ctx
        .stack
        .manifest()
        .map_err(|err| Box::new(err.problem()))?;
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let services = project.as_deref().map(services_config_dir);

    let landing = if projecting {
        committed_bytes(ctx, &host_fillers(ctx, &stack, project.as_deref())).await
    } else {
        0
    };
    let taken = ctx.stamp();
    let mut volumes = vec![Volume::measured(
        Role::Data,
        &root,
        &ctx.seams.filesystem.describe(&root).await,
        landing,
        taken,
    )];
    if let Some(at) = services.as_deref() {
        volumes.push(Volume::measured(
            Role::Services,
            at,
            &ctx.seams.filesystem.describe(at).await,
            0,
            taken,
        ));
    }
    Ok(Watched {
        root,
        services,
        project,
        stack,
        landing,
        volumes,
    })
}

/// Everything one reckoning is made of, and the client the completed downloads in
/// it were read from.
///
/// The client is carried rather than resolved again by whatever acts next. Resolving
/// it a second time is a second parse of the stack and a second chance for the two
/// halves of one errand to be addressed to different clients — and the errand that
/// removes one of those downloads has to be addressed to the client that reported it.
pub(crate) struct Gathered {
    /// What was measured.
    pub(crate) measured: Measured,
    /// The torrent client the completed downloads came from, where the stack has one
    /// this run can authenticate to.
    pub(crate) holder: Option<Box<dyn torrent::Fills>>,
}

/// Read everything one reckoning is made of.
pub(crate) async fn measure(ctx: &Ctx) -> Result<Gathered, Box<Problem>> {
    let watched = watched(ctx, true).await?;
    let project = watched.project.as_deref();

    // What the client is holding is read before the walk, because the walk keeps the
    // files of those downloads and of nothing else in particular.
    let fillers = host_fillers(ctx, &watched.stack, project);
    let holder = torrent_client(&download_targets(ctx, &fillers).await);
    let held = holding(holder.as_deref()).await;

    let mut data = Survey::beneath(
        &watched.root,
        held.iter().map(|download| download.name.clone()),
    );
    let walking = ctx
        .seams
        .occupancy
        .beneath(&watched.root)
        .await
        .map_err(|fault| Box::new(unreadable(&watched.root, &fault.message)))?;
    walked(walking, |occupant| data.add(occupant)).await;
    // The services' own files are read best-effort. Where they cannot be walked the
    // line for them is absent rather than the whole reckoning being refused: what an
    // operator came here for is where the media went.
    let mut services = Tally::default();
    let services_walked = match watched.services.as_deref() {
        Some(at) => ctx.seams.occupancy.beneath(at).await.ok(),
        None => None,
    };
    if let Some(walking) = services_walked {
        let mut counting = Counting::default();
        walked(walking, |occupant| counting.add(&occupant, &mut services)).await;
    }

    let (awaited, stalled) = queued(ctx, &watched.stack, project).await;
    let marked = marked(ctx, &held);
    Ok(Gathered {
        measured: Measured {
            volumes: watched.volumes,
            root: watched.root,
            data,
            services,
            landing: watched.landing,
            held,
            awaited,
            stalled,
            marked,
        },
        holder,
    })
}

/// Every file a walk sends, handed to `each` as it arrives.
pub(crate) async fn walked(
    mut walking: tokio::sync::mpsc::Receiver<crate::ports::occupancy::Occupant>,
    mut each: impl FnMut(crate::ports::occupancy::Occupant),
) {
    while let Some(occupant) = walking.recv().await {
        each(occupant);
    }
}

/// The completed downloads the torrent client is still holding.
///
/// Only a torrent client has an answer — Usenet has no seeding to have — so a
/// stack with no torrent client, or one lemonfiber cannot authenticate to, holds
/// nothing rather than failing the reading.
async fn holding(holder: Option<&dyn torrent::Fills>) -> Vec<Seeded> {
    match holder {
        Some(client) => client.seeding().await.unwrap_or_default(),
        None => Vec::new(),
    }
}

/// What the services are still waiting for, and which of it has stopped moving.
///
/// A service that will not answer contributes nothing to either. That is the safe
/// direction for the first — a download nothing is known to be waiting for is
/// judged on the filesystem's evidence rather than on a queue nobody read — and it
/// is the honest one for the second, since silence is not a stalled import.
async fn queued(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
) -> (BTreeSet<String>, Vec<Stalled>) {
    let targets = curator_targets(ctx, &host_fillers(ctx, manifest, project)).await;
    let read = futures_util::future::join_all(
        targets
            .iter()
            .map(|target| async move { target.asked.as_ref()?.queue().await.ok() }),
    )
    .await;

    let items: Vec<Queued> = read
        .into_iter()
        .flatten()
        .flat_map(|queue| queue.items)
        .collect();
    let awaited = items.iter().map(|item| item.title.clone()).collect();
    let stalled = items
        .iter()
        .filter(|item| item.is_stuck())
        .map(|item| Stalled {
            name: item.title.clone(),
            said: item.message.clone(),
        })
        .collect();
    (awaited, stalled)
}

/// Which of the downloads the operator has already asked to be left alone.
///
/// Read from the answers they gave the queue check rather than from a marker of
/// this command's own: having said once that an item is theirs to manage is having
/// said it, and asking again somewhere else would be this product forgetting.
fn marked(ctx: &Ctx, held: &[Seeded]) -> BTreeSet<String> {
    let accepted = crate::app::accepted::load(ctx);
    held.iter()
        .filter(|download| accepted.has(&format!("{}.{}", crate::queue::run::CHECK, download.name)))
        .map(|download| download.name.clone())
        .collect()
}

/// Take what the reading offered, and nothing else.
///
/// Each path is removed on its own so that one refusal does not stop the rest: a
/// file the operator's own account cannot touch is reported as left behind, with
/// the platform's words for why, and the room the others freed is still freed.
async fn reclaim(ctx: &Ctx, taking: Vec<crate::ports::occupancy::Occupant>) -> Reclaimed {
    let mut taken = Reclaimed {
        rehearsed: ctx.dry_run,
        gone: Vec::new(),
        bytes: 0,
        left: Vec::new(),
    };
    for occupant in taking {
        // A rehearsal says what would go and takes nothing, which is the same
        // promise every other write in this product makes.
        if ctx.dry_run {
            taken.gone.push(occupant.path.display().to_string());
            taken.bytes = taken.bytes.saturating_add(occupant.bytes);
            continue;
        }
        match ctx.seams.eraser.erase(&occupant.path).await {
            Ok(()) => {
                taken.gone.push(occupant.path.display().to_string());
                taken.bytes = taken.bytes.saturating_add(occupant.bytes);
            }
            Err(fault) => taken.left.push(Left {
                at: occupant.path.display().to_string(),
                why: fault.message,
            }),
        }
    }
    taken
}

/// The answer names an offer that is not the one standing now.
fn another_offer(standing: &str) -> Problem {
    Problem::new(
        ANOTHER_OFFER,
        "That answer was given for a different reading of the disk",
        "Every path a cleanup would take, and what each occupies, is in the name an \
         offer goes by, so an offer that has moved since it was read is a different \
         offer. Taking this one would be taking something nobody saw.",
        Remedy::new("Read the offer again, and answer the name it prints")
            .with_detail(format!("the offer standing now is {standing}")),
    )
    .in_state(State::Guided)
}

/// The answer narrows to something the offer does not hold as costing nothing.
fn not_on_offer(word: &str) -> Problem {
    Problem::new(
        NOT_ON_OFFER,
        format!("{word} is not on offer, so nothing was removed"),
        "An answer narrows only to the categories its offer names as costing nothing, and \
         each of them is one the operator agrees to apart.",
        Remedy::new("Read the offer again, and name a category it holds"),
    )
    .in_state(State::Guided)
}

/// There is nowhere to measure.
fn nowhere() -> Problem {
    Problem::new(
        NOWHERE_TO_MEASURE,
        "No data location is configured, so there is no disk to account for",
        "Where the media lives is what everything here is measured against, and \
         nothing has said where that is yet.",
        Remedy::new("Set the data location").with_detail("lemonfiber setup"),
    )
}

/// The data location is there and will not be read.
fn unreadable(root: &Path, said: &str) -> Problem {
    Problem::new(
        WALK_REFUSED,
        format!("The data location at {} could not be read", root.display()),
        "Nothing can be said about where the disk went without looking at what is \
         on it, and reporting an empty answer would read as an empty disk.",
        Remedy::new("Check that the account lemonfiber runs as can read the data location"),
    )
    .with_detail(said)
}

#[cfg(test)]
mod tests;
