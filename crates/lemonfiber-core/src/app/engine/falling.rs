//! Which of the services a start brought up did not stay up.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use super::settling::{lately, surveyed, POLL};
use crate::app::Ctx;
use crate::docker::{Service, State};
use crate::model::{Down, Fell, Waiting};
use crate::text::fitted;

/// How long a service with no check of its own stays up before it is taken to have stayed: the
/// run after which the engine starts its back-off over.
const STEADY: Duration = Duration::from_secs(10);

/// How long a service may be waiting to be started again before it is taken to be down: longer
/// than every wait of the engine's back-off before a service's tenth fall in a row.
const BETWEEN: Duration = Duration::from_secs(30);

/// The most characters of one line a service wrote that are said.
const LONGEST: usize = 500;

/// Where the watch over one service stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Watch {
    /// It fell over, and has not been seen running since the moment held.
    Fallen(SystemTime),
    /// It is running again since the moment held.
    Up(SystemTime),
    /// It stayed up.
    Stayed,
    /// It did not stay up, and how that was seen.
    Down(Fell),
}

impl Watch {
    /// Where the watch stands once the service reads `state` at `now`.
    fn seen(self, state: State, now: SystemTime) -> Self {
        let past = |since: SystemTime, most: Duration| {
            now.duration_since(since).is_ok_and(|been| been >= most)
        };
        match (self, state) {
            (Self::Stayed | Self::Down(_), _) | (Self::Up(_), State::Starting) => self,
            (_, State::Failed) => Self::Down(Fell::Stopped),
            (Self::Up(_), State::CrashLooping) => Self::Down(Fell::KeepsRestarting),
            (Self::Fallen(since), State::CrashLooping) if past(since, BETWEEN) => {
                Self::Down(Fell::KeepsRestarting)
            }
            (Self::Fallen(_), State::CrashLooping) => self,
            (_, State::Healthy) => Self::Stayed,
            (Self::Fallen(_), _) => Self::Up(now),
            (Self::Up(since), _) if past(since, STEADY) => Self::Stayed,
            (Self::Up(_), _) => self,
        }
    }

    /// Whether nothing more is to be learnt of the service.
    const fn over(self) -> bool {
        matches!(self, Self::Stayed | Self::Down(_))
    }

    /// How the service did not stay up, or nothing where it did.
    const fn fell(self) -> Option<Fell> {
        match self {
            Self::Stayed => None,
            Self::Down(how) => Some(how),
            Self::Fallen(_) | Self::Up(_) => Some(Fell::Undecided),
        }
    }
}

/// Each of `settled` that the start `started` and that did not stay up, with the last it
/// wrote and what the disk says, and every service as it was last read.
///
/// A reading the engine did not answer leaves each watch where it stood.
pub(super) async fn over(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    (profiles, addressed, held): (&[String], &[String], &[Waiting]),
    (settled, started): (Vec<Service>, impl Fn(&str) -> bool),
) -> (Vec<Service>, Vec<Down>) {
    let began = ctx.seams.clock.now();
    let mut watched: BTreeMap<String, Watch> = settled
        .iter()
        .filter(|service| started(&service.id))
        .filter(|service| fell(service.state))
        .map(|service| {
            let first = Watch::Fallen(began).seen(service.state, began);
            (service.id.clone(), first)
        })
        .collect();
    let mut services = settled;
    let beside = crate::app::plugins::read_beside(ctx, manifest);
    while watched.values().any(|watch| !watch.over()) {
        if ctx.seams.clock.now() >= began + ctx.patience {
            break;
        }
        tokio::time::sleep(POLL).await;
        let read = surveyed(ctx, manifest, profiles, (addressed, held), &beside).await;
        let read = read.ok();
        for service in read.iter().flatten() {
            if let Some(watch) = watched.get_mut(&service.id) {
                *watch = watch.seen(service.state, ctx.seams.clock.now());
            }
        }
        services = read.unwrap_or(services);
    }
    let fallen: BTreeMap<String, Fell> = watched
        .into_iter()
        .filter_map(|(id, watch)| watch.fell().map(|how| (id, how)))
        .collect();
    if fallen.is_empty() {
        return (services, Vec::new());
    }
    let because = crate::space::run::no_room_to_start(ctx).await;
    let secrets = super::first::withheld::held(ctx);
    let mut down = Vec::new();
    for (service, how) in services
        .iter()
        .filter_map(|one| fallen.get(&one.id).map(|how| (one, *how)))
    {
        let said = lately(ctx, std::slice::from_ref(&service.id))
            .await
            .into_iter()
            .map(|line| super::first::withheld::text(secrets.as_deref(), &line.line))
            .map(|line| fitted(&line, LONGEST))
            .collect();
        down.push(Down {
            service: service.id.clone(),
            name: service.name.clone(),
            how,
            said,
            because: because.clone(),
        });
    }
    (services, down)
}

/// Whether `state` is one a service that is not staying up reads as.
const fn fell(state: State) -> bool {
    matches!(state, State::CrashLooping | State::Failed)
}

#[cfg(test)]
mod tests;
