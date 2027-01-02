//! One service whose files are carried over: which volumes it had, what lies in the places
//! their files go to, and which of them comes along.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::refusing::{AGAIN, Refusal};
use super::{Mounting, Recorded, beside, operators, said};
use crate::app::Ctx;
use crate::error::Diagnose as _;
use crate::held::entries::Measured;
use crate::journal::Kind;
use crate::model::{CarriedOver, Outside};
use crate::nameless::{Volume, files, made_beside, weighed};
use crate::ports::docker::{Container, Nameless, Owner};
use crate::ports::filesystem::Lying;
use crate::stack::compose::Action;

/// One volume to carry over, and where to.
pub(super) struct Load {
    /// The volume.
    pub(super) volume: String,
    /// The directory its files go to.
    pub(super) to: PathBuf,
    /// What it holds.
    pub(super) holds: Arc<Measured>,
    /// Whether an earlier copy of it stands there that the service did not go on in.
    pub(super) is_stale: bool,
}

/// One service, and its container where it has one.
pub(super) struct One<'a> {
    pub(super) ctx: &'a Ctx,
    pub(super) service: &'a str,
    pub(super) container: Option<&'a Container>,
    /// Whether it goes for good.
    pub(super) for_good: bool,
}

impl One<'_> {
    /// Whose volumes the engine is asked for.
    pub(super) fn owner(&self) -> Owner {
        Owner {
            project: self.ctx.settings.project.clone(),
            service: self.service.to_owned(),
        }
    }

    /// Write down the volumes of the service, and carry over each `mounts` has a place for.
    pub(super) async fn carried(
        &self,
        mounts: &[Mounting],
        over: &mut CarriedOver,
    ) -> Result<(), Refusal> {
        let mut record = Recorded::read(self.ctx).map_err(|why| Refusal::over(&why))?;
        let has = self.has(&mut record).await?;
        let mut loads = Vec::new();
        let theirs = if self.for_good {
            Vec::new()
        } else {
            operators(self.ctx, self.service)
        };
        for mount in &theirs {
            for one in candidates(&has, &record, (self.service, mount)) {
                if !record.is_told(&one.volume, &mount.from.display().to_string()) {
                    self.left(&one, mount, &mut record, over).await?;
                }
            }
        }
        let own = mounts
            .iter()
            .filter(|mount| !theirs.iter().any(|one| one.at == mount.at));
        for mount in own {
            let mut load = None;
            for one in candidates(&has, &record, (self.service, mount)) {
                if record.is_told(&one.volume, &mount.from.display().to_string())
                    && matches!(self.standing(&mount.from)?, Standing::Full)
                {
                    continue;
                }
                let is_its = has.iter().any(|held| held.volume == one.volume);
                let found = if load.is_none() {
                    self.load(&one, mount, (mounts, &mut record), over).await?
                } else {
                    self.left(&one, mount, &mut record, over).await?;
                    None
                };
                let is_named = over.outside.iter().any(|held| held.volume == one.volume);
                if found.is_none() && !is_its && !is_named {
                    record
                        .done(self.ctx, self.service, &one.volume)
                        .map_err(|why| Refusal::over(&why))?;
                }
                load = load.or(found);
            }
            loads.extend(load);
        }
        if loads.is_empty() {
            return Ok(());
        }
        self.roomy(&loads).await?;
        let ran = self.stopped(&loads).await?;
        for load in loads {
            match self.moved(load).await {
                Ok(carried) => {
                    record
                        .done(self.ctx, self.service, &carried.volume)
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

    /// Name `one` as outside `mount` where it holds files, another volume being carried there or
    /// the mount being the operator's.
    async fn left(
        &self,
        one: &Nameless,
        mount: &Mounting,
        record: &mut Recorded,
        over: &mut CarriedOver,
    ) -> Result<(), Refusal> {
        let kept = self.ctx.seams.engine_volumes.kept(&one.volume).await;
        if !kept.map_err(|failure| Refusal::over(&failure.problem()))? {
            return Ok(());
        }
        let holds = weighed(&self.volume(&one.volume), &self.owner())
            .await
            .map_err(|why| Refusal::new(why.to_string(), AGAIN))?;
        if files(&holds.taken) > 0 {
            self.named(one, mount, record, over)?;
        }
        Ok(())
    }

    /// Name `one` as outside `mount`, once: on record it is told of from now on, but where the
    /// service goes for good, which is refused over it.
    fn named(
        &self,
        one: &Nameless,
        mount: &Mounting,
        record: &mut Recorded,
        over: &mut CarriedOver,
    ) -> Result<(), Refusal> {
        let outside = self.outside(one, mount);
        if !self.for_good {
            record
                .telling(self.ctx, (self.service, &one.volume), &outside.to)
                .map_err(|why| Refusal::over(&why))?;
        }
        over.outside.push(outside);
        Ok(())
    }

    /// `one`, whose files are not in `mount`.
    fn outside(&self, one: &Nameless, mount: &Mounting) -> Outside {
        let to = mount.from.display().to_string();
        Outside {
            service: self.service.to_owned(),
            volume: one.volume.clone(),
            beside: beside(self.ctx, self.service, (&mount.at, &to)),
            to,
        }
    }

    /// Each volume nobody named the container of the service has, written down in `record`:
    /// none where it has no container.
    async fn has(&self, record: &mut Recorded) -> Result<Vec<Nameless>, Refusal> {
        let Some(container) = self.container else {
            return Ok(Vec::new());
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
        let volumes = &self.ctx.seams.engine_volumes;
        if !volumes
            .kept(&one.volume)
            .await
            .map_err(|failure| Refusal::over(&failure.problem()))?
        {
            record
                .done(self.ctx, self.service, &one.volume)
                .map_err(|why| Refusal::over(&why))?;
            over.lost.push(self.outside(one, mount));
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
                        .done(self.ctx, self.service, &one.volume)
                        .map_err(|why| Refusal::over(&why))?;
                    return Ok(None);
                }
                true
            }
            Standing::Full => {
                self.named(one, mount, record, over)?;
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
            to: mount.from.clone(),
            holds: Arc::new(holds),
            is_stale,
        }))
    }

    /// The volume `name`, to be read.
    pub(super) fn volume<'a>(&'a self, name: &'a str) -> Volume<'a> {
        Volume {
            engine: self.ctx.seams.engine_volumes.as_ref(),
            name,
        }
    }

    /// What stands at `to`, no link followed.
    pub(super) fn standing(&self, to: &Path) -> Result<Standing, Refusal> {
        let within = crate::app::project::directory(self.ctx).unwrap_or_default();
        let unread = |why: String| {
            Refusal::new(
                format!("{} could not be read: {why}", to.display()),
                "Make that directory readable, then ask for the same again",
            )
        };
        match self.ctx.seams.confined.lies(to, &within) {
            Lying::Absent => Ok(Standing::Empty),
            Lying::Escaped => Err(Refusal::new(
                format!(
                    "{} is reached through a link, or could not be opened",
                    to.display()
                ),
                "Put a directory in the place of the link, or make it readable, then ask for the \
                 same again",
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
    pub(super) fn is_ours(&self, volume: &str, to: &Path) -> bool {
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
    pub(super) async fn is_same(&self, holds: &Measured, to: &Path) -> Result<bool, Refusal> {
        crate::nameless::is_same(self.ctx.seams.trees.as_ref(), &self.owner(), to, holds)
            .await
            .map_err(|why| Refusal::new(why.to_string(), AGAIN))
    }
}

/// What a directory a volume's files go to holds.
pub(super) enum Standing {
    /// Nothing, or it is not there.
    Empty,
    /// Something.
    Full,
}

/// Each volume `service` had at the path of `mount`: the one its container `has` first, then
/// those on `record`, the last one first.
pub(super) fn candidates(
    has: &[Nameless],
    record: &Recorded,
    (service, mount): (&str, &Mounting),
) -> Vec<Nameless> {
    let mut found: Vec<Nameless> = has
        .iter()
        .filter(|one| said(&one.at) == mount.at)
        .cloned()
        .collect();
    for one in record.at(service, &mount.at) {
        if !found.iter().any(|known| known.volume == one.volume) {
            found.push(Nameless {
                volume: one.volume.clone(),
                at: PathBuf::from(&one.at),
            });
        }
    }
    found
}
