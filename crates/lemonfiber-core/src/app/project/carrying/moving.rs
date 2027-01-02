//! Carrying what a service kept in one volume to its place: room for it first, then the
//! service stopped, then the copy made.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::refusing::Refusal;
use super::{ASIDE, Load, One};
use crate::app::project::converging::stopped;
use crate::app::project::handing::aimed;
use crate::bytes::humanize;
use crate::copying::Meter;
use crate::error::Diagnose as _;
use crate::journal::{Change, Kind};
use crate::model::Carried;
use crate::nameless::{Untold, carried, files, links, weighed};
use crate::ports::filesystem::Readable;
use crate::stack::compose::Action;

/// The bytes left free beside what is carried over, so a copy never takes the last of a disk
/// the services write on.
pub(super) const LEFT_FREE: u64 = 256 * 1024 * 1024;

impl One<'_> {
    /// Whether the disks `loads` go to have room for them.
    pub(super) async fn roomy(&self, loads: &[Load]) -> Result<(), Refusal> {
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
    pub(super) async fn stopped(&self, loads: &[Load]) -> Result<bool, Refusal> {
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
                    "Run lemonfiber down --service {}, then ask for the same again",
                    self.service
                ),
            ));
        }
        Ok(true)
    }

    /// Whether Compose did `action`.
    pub(super) async fn told(&self, action: &Action) -> bool {
        let command = aimed(self.ctx, &[self.service.to_owned()], action);
        let done = self.ctx.seams.runner.run(&command).await;
        done.is_ok_and(|output| output.succeeded())
    }

    /// Carry `load` over, now that nothing writes the volume: what was done.
    pub(super) async fn moved(&self, load: Load) -> Result<Carried, Refusal> {
        let ctx = self.ctx;
        let within = crate::app::project::directory(ctx).unwrap_or_default();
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
            Some(self.set_aside(&load.to).map_err(failed)?)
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
        crate::app::project::sparing::noted(ctx, std::slice::from_ref(&load.to))
            .map_err(|why| Refusal::over(&why))?;
        carried(&volume, trees, &owner, &load.to, through)
            .await
            .map_err(|why| failed(why.to_string()))?;
        let to = load.to.display().to_string();
        let register = crate::app::plugins::read_or_empty(ctx);
        let mut versions = register.installed().iter();
        let index = versions.find_map(|one| crate::plugin::indexes(one, &within).remove(&to));
        Ok(Carried {
            lacks: index.filter(|index| crate::model::is_missing(&load.to.join(index))),
            service: self.service.to_owned(),
            volume: load.volume,
            to,
            files: files(&holds.taken),
            bytes: holds.taken.bytes(),
            links: links(&holds.taken)
                .iter()
                .map(|link| link.display().to_string())
                .collect(),
            aside: aside.map(|path| path.display().to_string()),
            unread: false,
        })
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
            operation: crate::app::project::OPERATION.to_owned(),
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
