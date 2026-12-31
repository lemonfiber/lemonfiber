//! The files a service kept in a volume nobody named, carried into the mount the version that
//! is to run declares in its place, before the container that points to the volume goes.
//!
//! Which volumes a container has is written down before it goes, whether or not anything is
//! mounted in their place yet: once it is gone, nothing else says whose they are. A service
//! whose files cannot be carried over keeps its container and its volume, and what is asked of
//! every other service goes on.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use lemonfiber_ports::docker::{Container, Nameless, Owner};

use super::super::Ctx;
use super::converging::stopped;
use super::handing::aimed;
use crate::bytes::humanize;
use crate::copying::Meter;
use crate::error::{Diagnose as _, Problem};
use crate::held::entries::Measured;
use crate::journal::{Change, Kind};
use crate::model::{Carried, CarriedOver, Outside, Uncarried};
use crate::nameless::{carried, files, links, made_beside, weighed, Untold, Volume};
use crate::ports::filesystem::{Lying, Readable};
use crate::project::entry::MOUNT_TREE;
use crate::stack::compose::Action;

mod recorded;
use recorded::{said, Recorded};

/// The bytes left free beside what is carried over, so a copy never takes the last of a disk
/// the services write on.
const LEFT_FREE: u64 = 256 * 1024 * 1024;

/// What an earlier copy the service did not go on in is called, before the moment it was set
/// aside.
const ASIDE: &str = ".kept-";

/// A directory of a service's own, and the path inside its container it is mounted at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mounting {
    /// The directory on this machine.
    pub(crate) from: PathBuf,
    /// The path inside the container.
    pub(crate) at: String,
}

/// What an act did with the files services kept in volumes nobody named, kept while it runs.
#[derive(Debug, Default)]
pub struct Carrying(Mutex<Noted>);

/// What was noted so far.
#[derive(Debug, Default)]
struct Noted {
    /// What was done.
    over: CarriedOver,
    /// Each service whose files could not be carried over and that has no container, which a
    /// start leaves out.
    absent: BTreeSet<String>,
    /// Whether the operator said that such files stay where they are.
    is_let_be: bool,
}

impl Carrying {
    /// Note `over` beside what was noted before.
    pub(crate) fn noted(&self, over: CarriedOver) {
        self.with(|noted| {
            let before = std::mem::take(&mut noted.over);
            noted.over = before.and(over);
        });
    }

    /// Note that no start creates a container of `service`.
    fn left_out(&self, service: &str) {
        self.with(|noted| noted.absent.insert(service.to_owned()));
    }

    /// Leave the files where they are for the rest of this act, as the operator said.
    pub(crate) fn let_be(&self) {
        self.with(|noted| noted.is_let_be = true);
    }

    /// Whether the files are left where they are.
    pub(crate) fn lets_be(&self) -> bool {
        self.with(|noted| noted.is_let_be)
    }

    /// What was noted, and nothing of it any more.
    pub(crate) fn taken(&self) -> CarriedOver {
        self.with(|noted| std::mem::take(&mut noted.over))
    }

    /// `command`, a start, creating no container of a service whose files could not be carried
    /// over and that has none.
    pub(crate) fn without(&self, command: &[String]) -> Vec<String> {
        let absent = self.with(|noted| noted.absent.clone());
        crate::stack::compose::without(command, &absent)
    }

    /// `asked` of what was noted.
    fn with<T>(&self, asked: impl FnOnce(&mut Noted) -> T) -> T {
        asked(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// One volume to carry over, and where to.
struct Load {
    /// The volume.
    volume: String,
    /// The path inside the container it was mounted at.
    at: String,
    /// The directory its files go to.
    to: PathBuf,
    /// What it holds.
    holds: Arc<Measured>,
    /// Whether an earlier copy of it stands there that the service did not go on in.
    is_stale: bool,
}

/// Why the files of a service were not carried over.
struct Refusal {
    why: String,
    remedy: String,
}

impl Refusal {
    /// The refusal over `why`, undone by `remedy`.
    fn new(why: impl Into<String>, remedy: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            remedy: remedy.into(),
        }
    }

    /// The refusal over `problem`.
    fn over(problem: &Problem) -> Self {
        let remedy = problem.remedies.first();
        Self::new(
            problem
                .detail
                .clone()
                .unwrap_or_else(|| problem.summary.clone()),
            remedy.map_or_else(|| AGAIN.to_owned(), |remedy| remedy.action.clone()),
        )
    }
}

/// What to do about an engine that did not do its part.
const AGAIN: &str = "Check the container engine is running, then ask for the same again";

/// Each directory of its own the project as written mounts into `service`.
pub(crate) fn mounted(ctx: &Ctx, service: &str) -> Vec<Mounting> {
    let Some(directory) = super::directory(ctx) else {
        return Vec::new();
    };
    let text = std::fs::read_to_string(directory.join(crate::project::FILE)).unwrap_or_default();
    crate::project::document::mounts(&text, service)
        .into_iter()
        .map(|(from, at)| Mounting {
            from: directory.join(from.strip_prefix("./").unwrap_or(&from)),
            at,
        })
        .collect()
}

/// Before the containers of `going` are taken away and before anything of `starting` is
/// started: write down which volumes nobody named each container has, and carry the files of
/// each over where `mounts` names a directory of the service's own for its path that holds
/// nothing yet, stopping the service first. What a container that is gone already had is read
/// off the record.
pub(crate) async fn carried_over(
    ctx: &Ctx,
    (going, starting): (&[String], &[String]),
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> CarriedOver {
    let mut over = CarriedOver::default();
    if ctx.carrying.lets_be() {
        return over;
    }
    let containers = match ctx.seams.engine.list(&ctx.settings.project).await {
        Ok(listed) => listed,
        Err(failure) => {
            let refusal = Refusal::over(&failure.problem());
            over.uncarried
                .extend(going.iter().map(|one| not(one, &refusal)));
            return over;
        }
    };
    let mut services = going.to_vec();
    services.extend(starting.iter().filter(|one| !going.contains(one)).cloned());
    for service in &services {
        let container = containers
            .iter()
            .find(|one| one.service == *service && !one.one_off);
        if container.is_some() && !going.contains(service) {
            continue;
        }
        let one = One {
            ctx,
            service,
            container,
        };
        if let Err(refusal) = one.carried(&mounts(service), &mut over).await {
            over.uncarried.push(not(service, &refusal));
            if container.is_none() {
                ctx.carrying.left_out(service);
            }
        }
    }
    over
}

/// `service`, whose files were not carried over for `refusal`.
fn not(service: &str, refusal: &Refusal) -> Uncarried {
    Uncarried {
        service: service.to_owned(),
        why: refusal.why.clone(),
        remedy: refusal.remedy.clone(),
    }
}

/// One service, and its container where it has one.
struct One<'a> {
    ctx: &'a Ctx,
    service: &'a str,
    container: Option<&'a Container>,
}

impl One<'_> {
    /// Whose volumes the engine is asked for.
    fn owner(&self) -> Owner {
        Owner {
            project: self.ctx.settings.project.clone(),
            service: self.service.to_owned(),
        }
    }

    /// Write down the volumes of the service, and carry over each `mounts` has a place for.
    async fn carried(&self, mounts: &[Mounting], over: &mut CarriedOver) -> Result<(), Refusal> {
        let mut record = Recorded::read(self.ctx).map_err(|why| Refusal::over(&why))?;
        let had = self.had(&mut record, mounts).await?;
        let mut loads = Vec::new();
        for one in &had {
            let at = said(&one.at);
            let Some(mount) = mounts.iter().find(|mount| mount.at == at) else {
                continue;
            };
            if let Some(load) = self.load(one, mount, (mounts, &mut record), over).await? {
                loads.push(load);
            }
        }
        if loads.is_empty() {
            return Ok(());
        }
        self.roomy(&loads).await?;
        let ran = self.stopped(&loads).await?;
        for load in loads {
            match self.moved(load).await {
                Ok((carried, at)) => {
                    record
                        .done(self.ctx, self.service, &at)
                        .map_err(|why| Refusal::over(&why))?;
                    over.carried.push(carried);
                }
                Err(mut refusal) => {
                    if ran
                        && !self
                            .told(&Action::Restart(vec![self.service.to_owned()]))
                            .await
                    {
                        refusal.why = format!(
                            "{}. {} was stopped for it and did not start again",
                            refusal.why, self.service
                        );
                    }
                    return Err(refusal);
                }
            }
        }
        Ok(())
    }

    /// Each volume nobody named the service has: those of its container, written down in
    /// `record` first, or those on record for `mounts` where it has none.
    async fn had(
        &self,
        record: &mut Recorded,
        mounts: &[Mounting],
    ) -> Result<Vec<Nameless>, Refusal> {
        let Some(container) = self.container else {
            return Ok(mounts
                .iter()
                .filter_map(|mount| record.of(self.service, &mount.at))
                .map(|one| Nameless {
                    volume: one.volume.clone(),
                    at: PathBuf::from(&one.at),
                })
                .collect());
        };
        let had = self
            .ctx
            .seams
            .engine_volumes
            .nameless(&container.id)
            .await
            .map_err(|failure| Refusal::over(&failure.problem()))?;
        record
            .having(self.ctx, self.service, &had)
            .map_err(|why| Refusal::over(&why))?;
        Ok(had)
    }

    /// What there is to carry of `one` into `mount`: nothing where it holds no file, where the
    /// engine keeps it no longer, and where the mount holds its files already or others.
    async fn load(
        &self,
        one: &Nameless,
        mount: &Mounting,
        (mounts, record): (&[Mounting], &mut Recorded),
        over: &mut CarriedOver,
    ) -> Result<Option<Load>, Refusal> {
        let at = said(&one.at);
        let outside = || Outside {
            service: self.service.to_owned(),
            volume: one.volume.clone(),
            to: mount.from.display().to_string(),
        };
        let volumes = &self.ctx.seams.engine_volumes;
        if !volumes
            .kept(&one.volume)
            .await
            .map_err(|failure| Refusal::over(&failure.problem()))?
        {
            record
                .done(self.ctx, self.service, &at)
                .map_err(|why| Refusal::over(&why))?;
            over.lost.push(outside());
            return Ok(None);
        }
        let holds = weighed(&self.volume(&one.volume), &self.owner())
            .await
            .map_err(|why| Refusal::new(why.to_string(), AGAIN))?;
        if files(&holds.taken) == 0 {
            return Ok(None);
        }
        let is_stale = match self.standing(&mount.from)? {
            Standing::Empty => false,
            Standing::Full if self.is_ours(&one.volume, &mount.from) => {
                if self.container.is_none() || self.is_same(&holds, &mount.from).await? {
                    record
                        .done(self.ctx, self.service, &at)
                        .map_err(|why| Refusal::over(&why))?;
                    return Ok(None);
                }
                true
            }
            Standing::Full => {
                over.outside.push(outside());
                return Ok(None);
            }
        };
        let beside = made_beside(&mount.from);
        if let Some(taken) = mounts.iter().find(|other| {
            beside
                .iter()
                .any(|path| other.from.starts_with(path) || path.starts_with(&other.from))
        }) {
            return Err(Refusal::new(
                format!(
                    "{} is mounted into {} itself, where the copy would stand until it is whole",
                    taken.from.display(),
                    self.service
                ),
                "Ask whoever maintains the plugin to give that directory another name",
            ));
        }
        Ok(Some(Load {
            volume: one.volume.clone(),
            at,
            to: mount.from.clone(),
            holds: Arc::new(holds),
            is_stale,
        }))
    }

    /// The volume `name`, to be read.
    fn volume<'a>(&'a self, name: &'a str) -> Volume<'a> {
        Volume {
            engine: self.ctx.seams.engine_volumes.as_ref(),
            name,
        }
    }

    /// What stands at `to`, no link followed.
    fn standing(&self, to: &Path) -> Result<Standing, Refusal> {
        let within = super::directory(self.ctx).unwrap_or_default();
        let unread = |why: String| {
            Refusal::new(
                format!("{} could not be read: {why}", to.display()),
                "Make that directory readable, then ask for the same again",
            )
        };
        match self.ctx.seams.confined.lies(to, &within) {
            Lying::Absent => Ok(Standing::Empty),
            Lying::Escaped => Err(Refusal::new(
                format!("{} is reached through a link", to.display()),
                "Put a directory in the place of the link, then ask for the same again",
            )),
            Lying::Plain => {
                let mut held = std::fs::read_dir(to).map_err(|error| unread(error.to_string()))?;
                Ok(if held.next().is_none() {
                    Standing::Empty
                } else {
                    Standing::Full
                })
            }
        }
    }

    /// Whether the journal says the files at `to` were copied out of `volume`.
    fn is_ours(&self, volume: &str, to: &Path) -> bool {
        let to = to.display().to_string();
        crate::app::targets::layout(self.ctx)
            .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
            .is_some_and(|journal| {
                journal.changes().iter().any(|change| {
                    matches!(&change.kind, Kind::Copied { volume: from, to: into }
                        if from == volume && *into == to)
                })
            })
    }

    /// Whether the directory `to` holds what the volume weighed as `holds` does.
    async fn is_same(&self, holds: &Measured, to: &Path) -> Result<bool, Refusal> {
        crate::nameless::is_same(self.ctx.seams.trees.as_ref(), &self.owner(), to, holds)
            .await
            .map_err(|why| Refusal::new(why.to_string(), AGAIN))
    }

    /// Whether the disks `loads` go to have room for them.
    async fn roomy(&self, loads: &[Load]) -> Result<(), Refusal> {
        let needed: u64 = loads
            .iter()
            .map(|load| load.holds.taken.bytes())
            .fold(0, u64::saturating_add);
        let unread = |why: String| {
            Refusal::new(
                format!("the free space could not be read: {why}"),
                "Ask for the same again; if it stays, run lemonfiber doctor",
            )
        };
        let archives = self.ctx.archives.as_ref();
        let vault = archives.ok_or_else(|| unread("nothing here reads it".to_owned()))?;
        for load in loads {
            let space = vault.vault.space(&load.to, &[]).await;
            let free = space.map_err(|why| unread(why.message))?.available;
            if free < needed.saturating_add(LEFT_FREE) {
                return Err(Refusal::new(
                    format!(
                        "the files {} keeps take {}, and the disk {} is on has {} free",
                        self.service,
                        humanize(needed),
                        load.to.display(),
                        humanize(free)
                    ),
                    format!(
                        "Free {} on that disk, then ask for the same again",
                        humanize(needed.saturating_add(LEFT_FREE).saturating_sub(free))
                    ),
                ));
            }
        }
        Ok(())
    }

    /// Stop the service, once what is to be moved is said, and see that it stands still:
    /// whether it ran.
    async fn stopped(&self, loads: &[Load]) -> Result<bool, Refusal> {
        let running = self.container.filter(|container| !stopped(container));
        for load in loads {
            self.ctx
                .narrator
                .say(&moving(self.service, load, running.is_some()))
                .await;
        }
        let Some(container) = running else {
            return Ok(false);
        };
        self.told(&Action::Stop(vec![self.service.to_owned()]))
            .await;
        let listed = self.ctx.seams.engine.list(&self.ctx.settings.project).await;
        let still = listed
            .map_err(|failure| Refusal::over(&failure.problem()))?
            .into_iter()
            .any(|one| one.id == container.id && !stopped(&one));
        if still {
            return Err(Refusal::new(
                format!(
                    "{} did not stop, and files that change cannot be copied",
                    self.service
                ),
                format!(
                    "Run lemonfiber stop {}, then ask for the same again",
                    self.service
                ),
            ));
        }
        Ok(true)
    }

    /// Whether Compose did `action`.
    async fn told(&self, action: &Action) -> bool {
        let command = aimed(self.ctx, &[self.service.to_owned()], action);
        let done = self.ctx.seams.runner.run(&command).await;
        done.is_ok_and(|output| output.succeeded())
    }

    /// Carry `load` over, now that nothing writes the volume: what was done, and the path
    /// inside the container it was for.
    async fn moved(&self, load: Load) -> Result<(Carried, String), Refusal> {
        let ctx = self.ctx;
        let within = super::directory(ctx).unwrap_or_default();
        let owner = self.owner();
        let volume = self.volume(&load.volume);
        let failed = |why: String| {
            Refusal::new(
                why,
                "Check the container engine is running and the disk is writable, then ask for \
                 the same again",
            )
        };
        let holds = weighed(&volume, &owner)
            .await
            .map_err(|why| failed(why.to_string()))?;
        let aside = if load.is_stale {
            Some(self.set_aside(&load.to).map_err(&failed)?)
        } else {
            None
        };
        let above = crate::within::directory_of(&load.to);
        ctx.seams
            .confined
            .made(above, &within, Readable::Shared)
            .map_err(|why| failed(why.message))?;
        self.journalled(&load)?;
        let trees = ctx.seams.trees.as_ref();
        let holds = Arc::new(holds);
        let through = (Arc::clone(&holds), Arc::new(Untold) as Arc<dyn Meter>);
        carried(&volume, trees, &owner, &load.to, through)
            .await
            .map_err(|why| failed(why.to_string()))?;
        let carried = Carried {
            service: self.service.to_owned(),
            volume: load.volume,
            to: load.to.display().to_string(),
            files: files(&holds.taken),
            bytes: holds.taken.bytes(),
            links: links(&holds.taken)
                .iter()
                .map(|link| link.display().to_string())
                .collect(),
            aside: aside.map(|path| path.display().to_string()),
        };
        Ok((carried, load.at))
    }

    /// Put the earlier copy at `to` beside it, under a name nothing has.
    fn set_aside(&self, to: &Path) -> Result<PathBuf, String> {
        let mut name = to.file_name().unwrap_or_default().to_os_string();
        name.push(format!("{ASIDE}{}", self.ctx.stamp().seconds()));
        let aside = to.with_file_name(name);
        if std::fs::symlink_metadata(&aside).is_ok() {
            return Err(format!("{} is there already", aside.display()));
        }
        std::fs::rename(to, &aside)
            .map(|()| aside)
            .map_err(|error| format!("{} could not be set aside: {error}", to.display()))
    }

    /// Journal that `load` is copied, before it is.
    fn journalled(&self, load: &Load) -> Result<(), Refusal> {
        let Some(paths) = crate::app::targets::layout(self.ctx) else {
            return Ok(());
        };
        let to = load.to.display().to_string();
        let change = Change {
            at: self.ctx.stamp(),
            operation: super::OPERATION.to_owned(),
            target: to.clone(),
            kind: Kind::Copied {
                volume: load.volume.clone(),
                to,
            },
        };
        crate::app::recover::journalled(&paths.journal(), &[change])
            .map_err(|failure| Refusal::over(&failure.problem()))
    }
}

/// What a directory a volume's files go to holds.
enum Standing {
    /// Nothing, or it is not there.
    Empty,
    /// Something.
    Full,
}

/// What is said before `load` of `service` is moved, `runs` where it is stopped for it.
fn moving(service: &str, load: &Load, runs: bool) -> String {
    let taken = &load.holds.taken;
    let stops = if runs {
        format!(" {service} is stopped until that is done.")
    } else {
        String::new()
    };
    format!(
        "{service} kept {} files ({}) in a Docker volume without a name, where an update would \
         lose sight of them. They are copied to {} now.{stops} The volume keeps its own copy.",
        files(taken),
        humanize(taken.bytes()),
        load.to.display()
    )
}

/// Carry over all that `services`, whose containers go for good, kept in volumes nobody named:
/// into what `mounts` says they mount there, or into a directory of the service's own tree
/// named after the path inside its container.
///
/// # Errors
///
/// The first service whose files could not be carried over, or whose place for them holds
/// others.
pub(crate) async fn into_their_trees(
    ctx: &Ctx,
    services: &[String],
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> Result<CarriedOver, Uncarried> {
    let had = had(ctx, services).await;
    let places = |service: &str| {
        let mut places = mounts(service);
        let more: Vec<Mounting> = had
            .iter()
            .filter(|(whose, at)| whose == service && !places.iter().any(|one| one.at == *at))
            .filter_map(|(_, at)| unmounted(ctx, service, at))
            .collect();
        places.extend(more);
        places
    };
    let mut over = carried_over(ctx, (services, &[]), &places).await;
    if !over.uncarried.is_empty() {
        return Err(over.uncarried.swap_remove(0));
    }
    match over.outside.first() {
        Some(outside) => Err(occupied(outside)),
        None => Ok(over),
    }
}

/// Each path inside a container of one of `services` a volume nobody named is mounted at, with
/// the service.
async fn had(ctx: &Ctx, services: &[String]) -> Vec<(String, String)> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let mut had = Vec::new();
    for container in listed.unwrap_or_default() {
        if container.one_off || !services.contains(&container.service) {
            continue;
        }
        let volumes = ctx.seams.engine_volumes.nameless(&container.id).await;
        had.extend(
            volumes
                .unwrap_or_default()
                .iter()
                .map(|one| (container.service.clone(), said(&one.at))),
        );
    }
    had
}

/// The refusal over `outside`, whose place holds other files.
fn occupied(outside: &Outside) -> Uncarried {
    Uncarried {
        service: outside.service.clone(),
        why: format!(
            "{} holds other files already, and those in the volume {} would be left out",
            outside.to, outside.volume
        ),
        remedy: format!("Move what is in {} elsewhere", outside.to),
    }
}

/// The directory of `service` its files at `at` go to where the version installed mounts
/// nothing there, or nothing where `at` is no path a service mounts at.
fn unmounted(ctx: &Ctx, service: &str, at: &str) -> Option<Mounting> {
    let inside = at.strip_prefix('/')?;
    lemonfiber_manifest::container::is_source(inside).then_some(())?;
    Some(Mounting {
        from: super::directory(ctx)?
            .join(MOUNT_TREE)
            .join(service)
            .join(inside),
        at: at.to_owned(),
    })
}

#[cfg(test)]
mod tests;
