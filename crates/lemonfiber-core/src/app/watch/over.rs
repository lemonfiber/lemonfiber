//! What ran over the data location before anything here could look at it, as after a restart,
//! where the engine brings the containers back first: stopped where the location is not there,
//! and restarted where it turned up behind them, since a running container keeps what lay at
//! that path when it started.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use futures_util::future::join_all;

use crate::error::Problem;
use crate::journal::Kind;
use crate::model::{Unguarded, Unstopped};
use crate::ports::docker::{Container, Mounted};
use crate::ports::filesystem::{Presence, Volume};
use crate::ports::hosting::Standing as Hosted;
use crate::project::entry::LIBRARY_TARGET;

use super::super::engine::grounded::{self, Standing};
use super::super::Ctx;
use super::asking::PATIENCE;
pub(in crate::app) use super::held::Halt;
use super::held::{here, lies_on, named, ran, reached, running, runs, stopped, stopping};
use super::recording;

/// How many times what runs over a missing location is stopped: the engine may still be
/// bringing containers back at the first.
const PASSES: u32 = 2;

/// What a location that was not there at the first look comes to.
pub(in crate::app) enum Turned {
    /// It is there, on this volume.
    Up {
        /// The volume.
        volume: u64,
        /// Whether any look before found it away, rather than only silent.
        after_away: bool,
    },
    /// It does not answer, or this machine does not say.
    Quiet,
    /// It is still not there, and why.
    Away(Box<Problem>),
}

/// What stopping what runs over a missing location ended in.
pub(in crate::app) enum Ended {
    /// What the stops came to, with the location away at each of them.
    Stopped(Halt),
    /// The location is there again, on this volume, before anything was stopped: what ran over
    /// it was restarted.
    Back(u64),
    /// Nothing was stopped: the location does not answer, or the engine does not say what runs.
    Quiet,
}

/// Look again at `root`, which was not there, up to `looks` times.
pub(in crate::app) async fn awaited(
    ctx: &Ctx,
    volume: &dyn Volume,
    root: &Path,
    (looks, again): (u32, Duration),
) -> Turned {
    ctx.narrator.say(&grounded::waiting_for(root)).await;
    let mut turned = Turned::Quiet;
    let mut after_away = false;
    for _ in 0..looks {
        tokio::time::sleep(again).await;
        turned = match looked(ctx, volume, root).await {
            Some(Standing::On(volume)) => return Turned::Up { volume, after_away },
            Some(Standing::Away(why)) => {
                after_away = true;
                Turned::Away(why)
            }
            Some(Standing::Unsaid) | None => Turned::Quiet,
        };
    }
    turned
}

/// Where `root` stands, or nothing where it does not answer in time.
pub(in crate::app) async fn looked(
    ctx: &Ctx,
    volume: &dyn Volume,
    root: &Path,
) -> Option<Standing> {
    tokio::time::timeout(PATIENCE, grounded::standing(ctx, volume, root))
        .await
        .ok()
}

/// The services of `services`, or every one of the project where they are not known, over the
/// data location `root`.
pub(in crate::app) struct Over<'a> {
    ctx: &'a Ctx,
    root: &'a Path,
    services: Option<Vec<String>>,
    /// Who acts, as the history says it.
    by: &'static str,
}

/// How a container sees the data location beside how this machine does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sees {
    /// The same volume.
    Same,
    /// Another one: what lay at the path when it started.
    Other,
    /// It cannot be told.
    Unsaid,
}

impl<'a> Over<'a> {
    /// The services `forms` come to under `ctx`, for `by`.
    pub(in crate::app) async fn forms(
        ctx: &'a Ctx,
        root: &'a Path,
        forms: &[String],
        by: &'static str,
    ) -> Self {
        Self::services(ctx, root, reached(ctx, forms).await, by)
    }

    /// Those of `services`, for `by`.
    pub(super) const fn services(
        ctx: &'a Ctx,
        root: &'a Path,
        services: Option<Vec<String>>,
        by: &'static str,
    ) -> Self {
        Self {
            ctx,
            root,
            services,
            by,
        }
    }

    /// Stop each of them that runs over the location, which `volume` finds not to be there
    /// right before each pass. One that is back has what still runs over it restarted instead,
    /// and one that does not answer has nothing more stopped.
    pub(in crate::app) async fn stop(&self, volume: &dyn Volume, again: Duration) -> Ended {
        let mut halt = Halt::default();
        let mut taken = BTreeSet::new();
        let mut ended = Ended::Quiet;
        for pass in 0..PASSES {
            if pass > 0 {
                tokio::time::sleep(again).await;
            }
            match looked(self.ctx, volume, self.root).await {
                Some(Standing::Away(_)) => {}
                Some(Standing::On(volume)) => {
                    self.restart().await;
                    ended = Ended::Back(volume);
                    break;
                }
                Some(Standing::Unsaid) | None => {
                    ended = Ended::Quiet;
                    break;
                }
            }
            let Some((theirs, beside)) = self.mounting().await else {
                continue;
            };
            ended = Ended::Stopped(Halt::default());
            if self.by == recording::WATCH && !theirs.is_empty() {
                recording::guarded(self.ctx).await;
            }
            let stops = join_all(theirs.iter().map(|one| stopped(self.ctx, one))).await;
            halt.unstopped = stops.into_iter().filter_map(Result::err).collect();
            halt.stopped = halt.unstopped.is_empty();
            taken.extend(named(&theirs, &halt.unstopped));
            halt.outside = beside
                .iter()
                .map(|one| Unguarded {
                    service: one.service.clone(),
                    command: stopping(self.ctx, one),
                })
                .collect();
        }
        halt.services = taken.into_iter().collect();
        if halt.found_nothing() {
            return ended;
        }
        recording::recorded(self.ctx, self.by, &halt.services).await;
        Ended::Stopped(halt)
    }

    /// Restart each of them that runs over the location, which turned up only after they were
    /// started, save one that sees it already; say which and why.
    pub(in crate::app) async fn restart(&self) {
        self.restarting(|sees| sees != Sees::Same).await;
    }

    /// Restart each of them that does not see the location though it is there, where that can
    /// be told; say which and why.
    pub(in crate::app) async fn restart_blind(&self) {
        self.restarting(|sees| sees == Sees::Other).await;
    }

    async fn restarting(&self, due: impl Fn(Sees) -> bool) {
        let Some((theirs, _)) = self.mounting().await else {
            return;
        };
        let seen = join_all(theirs.iter().map(|one| self.sees(one))).await;
        let blind: Vec<Container> = theirs
            .into_iter()
            .zip(seen)
            .filter(|(_, sees)| due(*sees))
            .map(|(one, _)| one)
            .collect();
        if blind.is_empty() {
            return;
        }
        let restarts = join_all(blind.iter().map(|one| ran(self.ctx, "restart", one))).await;
        let left: Vec<Unstopped> = restarts.into_iter().filter_map(Result::err).collect();
        let again = named(&blind, &left);
        let narrator = &self.ctx.narrator;
        if !again.is_empty() {
            narrator
                .say(&format!(
                    "the data drive turned up after these had started, so they were restarted: \
                     {}. A service that runs on keeps writing to the folder that was there \
                     before the drive",
                    again.join(", ")
                ))
                .await;
        }
        for one in &left {
            narrator
                .say(&format!(
                    "{} started before the data drive was there and could not be restarted: {}. \
                     Until it is, it writes to the folder that was there before the drive",
                    one.service, one.because
                ))
                .await;
        }
        recording::noted(self.ctx, self.by, &again, |service| Kind::Restarted {
            service: service.to_owned(),
        })
        .await;
    }

    /// Each running container over the location, as those of these services and the others, or
    /// nothing where the engine does not say.
    async fn mounting(&self) -> Option<(Vec<Container>, Vec<Container>)> {
        Some(self.standing(running(self.ctx).await?).await)
    }

    /// Take away each of them that is over the location and does not run, so what starts it
    /// again makes it anew.
    pub(in crate::app) async fn taken_away(&self) {
        let project = &self.ctx.settings.project;
        let listing = self.ctx.seams.engine.list(project);
        let Ok(Ok(listed)) = tokio::time::timeout(PATIENCE, listing).await else {
            return;
        };
        let down = |one: &Container| one.project == *project && !one.one_off && !runs(one);
        let down: Vec<Container> = listed.into_iter().filter(down).collect();
        let (theirs, _) = self.standing(down).await;
        let _ = join_all(theirs.iter().map(|one| ran(self.ctx, "rm", one))).await;
    }

    /// Each of `containers` over the location, as those of these services and the others.
    async fn standing(&self, containers: Vec<Container>) -> (Vec<Container>, Vec<Container>) {
        let over = join_all(containers.iter().map(|one| self.lies_over(one))).await;
        containers
            .into_iter()
            .zip(over)
            .filter_map(|(one, over)| over.then_some(one))
            .partition(|one| {
                self.services
                    .as_ref()
                    .is_none_or(|services| services.contains(&one.service))
            })
    }

    /// Whether `container` is over the location: by the path the engine says, or, where that is
    /// nowhere on this machine by any name known for it, by the path lemonfiber wrote for it,
    /// which is the data location for a service that takes the library and none for any other.
    async fn lies_over(&self, container: &Container) -> bool {
        if lies_on(container, self.root) {
            return true;
        }
        let library = |one: &&Mounted| one.destination == Path::new(LIBRARY_TARGET);
        let Some(library) = container.mounts.iter().find(library) else {
            return false;
        };
        let written = self.ctx.settings.data_root.as_deref();
        let given = grounded::declared_mounting(self.ctx, &container.service)
            && written.is_some_and(|written| written.starts_with(self.root));
        if !given {
            return false;
        }
        let named = here(&library.source);
        let looks = join_all(named.iter().map(|one| self.presence(one))).await;
        looks.iter().all(|look| *look == Some(Presence::Gone))
    }

    /// How `container` sees the location, held to a second directory of this machine it has
    /// mounted: where it numbers that one's volume otherwise too, its numbers say nothing.
    async fn sees(&self, container: &Container) -> Sees {
        let over = |one: &&Mounted| one.source.starts_with(self.root);
        let data = container.mounts.iter().find(over);
        let beside = container.mounts.iter().find(|one| !over(one));
        let (Some(data), Some(beside)) = (data, beside) else {
            return Sees::Unsaid;
        };
        let argv = [
            "stat".to_owned(),
            "-c".to_owned(),
            "%d".to_owned(),
            data.destination.display().to_string(),
            beside.destination.display().to_string(),
        ];
        let asking = self.ctx.seams.engine.exec(&container.id, &argv);
        let Ok(Ok(answered)) = tokio::time::timeout(PATIENCE, asking).await else {
            return Sees::Unsaid;
        };
        let inside: Vec<Presence> = answered
            .stdout
            .lines()
            .filter_map(|line| line.trim().parse().ok().map(Presence::On))
            .collect();
        let here = (
            self.volume(&data.source).await,
            self.volume(&beside.source).await,
        );
        match (inside.as_slice(), here) {
            ([data, beside], (Some(here), Some(there))) if *beside == there => {
                if *data == here {
                    Sees::Same
                } else {
                    Sees::Other
                }
            }
            _ => Sees::Unsaid,
        }
    }

    /// The volume `path` is on here, where this machine says it in time.
    async fn volume(&self, path: &Path) -> Option<Presence> {
        let found = self.presence(path).await?;
        matches!(found, Presence::On(_)).then_some(found)
    }

    /// What is at `path` here, where this machine says it in time.
    async fn presence(&self, path: &Path) -> Option<Presence> {
        let looking = self.ctx.seams.volume.presence(path);
        tokio::time::timeout(PATIENCE, looking).await.ok()
    }
}

/// The command that starts the guard again, where the operator has it installed and it does not
/// run.
pub(in crate::app) async fn guards_again(ctx: &Ctx) -> Option<String> {
    guard(ctx, |standing| standing == Hosted::Stopped).await
}

/// The command that starts the guard again once it ended, where the operator has it installed.
pub(super) async fn installed(ctx: &Ctx) -> Option<String> {
    guard(ctx, |standing| standing != Hosted::Absent).await
}

async fn guard(ctx: &Ctx, holds: impl Fn(Hosted) -> bool) -> Option<String> {
    let name = crate::app::command::Hostable::Watch.name();
    let held = ctx.seams.hosting.standing(name).await.ok()?;
    holds(held.standing).then(|| format!("{} hosting install {name}", crate::PRODUCT))
}

/// The command that starts `forms` again once the drive is back.
pub(in crate::app) fn starts_again(forms: &[String]) -> String {
    std::iter::once("lemonfiber up")
        .chain(forms.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests;
