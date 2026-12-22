//! The siblings a recorded service names in `joins`: each served fresh from its pin before
//! the service, from a throwaway copy of its own starting files, on the one network the
//! service then joins, waited on until healthy, and removed with it. Every secret is one
//! value across every container of the run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::addressed::Addressed;
use super::fenced::Fences;
use super::minted::{environment, Minting};
use super::scrubbed::Scrub;
use super::served::{healthy, LOG_LINES};
use super::settled::{inside, library, mountable, settled_as};
use super::stood_in::StandIns;
use super::Recorder;
use crate::plugin::container::LOOPBACK;
use crate::plugin::installed::Placed;
use crate::plugin::program::{Operator, Starting, Throwaway};
use crate::ports::serving::{Serve, Served};

/// One sibling a service names in `joins`, as its manifest declares it and as installing
/// places it.
pub(super) type Sibling<'a> = (&'a lemonfiber_plugin::Service, &'a Placed);

/// What starting a recording's containers is called where a fence refused something
/// meanwhile.
const STARTING: &str = "starting the recording's containers";

/// The step a recording names where a joined sibling could not be prepared or started.
pub(super) const JOINED: &str = "joined sibling";

/// Each of `siblings` that one of `naming` names in `joins`, once, in the order they name
/// them.
pub(super) fn named<'a, 'p>(
    siblings: &[Sibling<'a>],
    naming: impl IntoIterator<Item = &'p Placed>,
) -> Vec<Sibling<'a>> {
    let mut named: Vec<Sibling<'a>> = Vec::new();
    for id in naming.into_iter().flat_map(|placed| &placed.fields.joins) {
        let sibling = siblings.iter().find(|(service, _)| service.id == *id);
        if let Some(&sibling) = sibling.filter(|_| !named.iter().any(|(one, _)| one.id == *id)) {
            named.push(sibling);
        }
    }
    named
}

/// Each joined sibling with its throwaway copy and library, made before any container
/// starts.
#[derive(Default)]
pub(super) struct Copies<'a> {
    each: Vec<(Sibling<'a>, Throwaway, Option<PathBuf>)>,
}

impl<'a> Copies<'a> {
    /// A throwaway copy of each sibling's starting files beneath the plugin's source at
    /// `root`, with its library and its further mounts; or why one could not be made.
    pub(super) fn of(
        siblings: &[Sibling<'a>],
        root: &Path,
        random: &dyn crate::ports::random::Random,
    ) -> Result<Self, String> {
        siblings
            .iter()
            .map(|&(service, placed)| {
                let copy = Throwaway::recording(
                    Starting {
                        root,
                        service: &placed.service,
                    },
                    &service.recorded_replacements,
                    random,
                )?;
                copy.recorded(root, &service.recorded_files)?;
                let data = library(placed, &copy)?;
                mountable(placed, &copy)?;
                Ok(((service, placed), copy, data))
            })
            .collect::<Result<Vec<_>, String>>()
            .map(|each| Self { each })
    }

    /// Each secret their copies' files name, with the value written for it.
    pub(super) fn written(&self) -> impl Iterator<Item = (&str, &str)> {
        self.each.iter().flat_map(|(_, copy, _)| copy.written())
    }

    /// Every value minted for their copies.
    pub(super) fn made(&self) -> impl Iterator<Item = &str> {
        self.each.iter().flat_map(|(_, copy, _)| copy.made())
    }

    /// Each sibling's container as lemonfiber runs it, run as `operator`, each secret its
    /// environment names the value `secrets` holds for it or one minted now and kept there,
    /// and each setting declaring a stand-in given one from `stand_ins`.
    pub(super) fn serves(
        &self,
        minting: &Minting<'_>,
        secrets: &mut BTreeMap<String, String>,
        stand_ins: &mut StandIns,
        operator: &Operator,
        made: &mut Vec<String>,
    ) -> Result<Vec<(Sibling<'a>, Serve)>, String> {
        let mut serves = Vec::new();
        for &(sibling, ref copy, ref data) in &self.each {
            let (_, placed) = sibling;
            let secreted = environment(minting, secrets, placed, made)?;
            let stood = stand_ins.settings(placed, minting.random)?;
            let settled = settled_as(placed, copy, data.as_deref(), operator);
            let serve = Serve {
                env: settled
                    .env
                    .iter()
                    .chain(&stood)
                    .chain(&secreted)
                    .cloned()
                    .collect(),
                ..settled
            };
            serves.push((sibling, serve));
        }
        Ok(serves)
    }
}

/// Each sibling of `serves` started inside its fence on the run's network, and each waited
/// on until healthy before the next starts: every container started, and why not every
/// sibling came up where one did not.
pub(super) async fn up(
    recorder: Recorder<'_>,
    fences: &Fences<'_>,
    serves: &[(Sibling<'_>, Serve)],
) -> (Vec<Served>, Option<String>) {
    let mut up: Vec<Served> = Vec::new();
    for ((service, placed), serve) in serves {
        let sibling = match fences.started(serve, up.first()).await {
            Ok(sibling) => sibling,
            Err(why) => return (up, Some(format!("{}: {why}", placed.service))),
        };
        let http = Addressed::to(recorder.transport.opened(), LOOPBACK, inside(placed));
        let unready = healthy(
            recorder.serving,
            http.as_ref(),
            service.health.as_ref(),
            &sibling,
            recorder.patience,
        )
        .await
        .err();
        up.push(sibling);
        if let Some(why) = unready {
            return (up, Some(format!("{}: {why}", placed.service)));
        }
    }
    (up, None)
}

/// Why a service, or a sibling started before it, did not start: the step, why, and the
/// log of the last sibling that ran, each scrubbed of what the run made and every sibling.
pub(super) struct Unstarted {
    pub(super) step: &'static str,
    pub(super) why: String,
    pub(super) log: Vec<String>,
}

/// Every sibling started and waited on, then `serve` on the run's network, with the
/// siblings that run; every sibling removed again where any of them or `serve` did not
/// start, and why named by what a fence refused meanwhile where one refused anything.
pub(super) async fn started_after(
    recorder: Recorder<'_>,
    fences: &Fences<'_>,
    siblings: &[(Sibling<'_>, Serve)],
    serve: &Serve,
    made: &[String],
) -> Result<(Served, Vec<Served>), Unstarted> {
    let (up, unjoined) = up(recorder, fences, siblings).await;
    let served = match unjoined {
        Some(why) => Err((JOINED, why)),
        None => fences
            .started(serve, up.first())
            .await
            .map_err(|why| ("container", why)),
    };
    match served {
        Ok(served) => Ok((served, up)),
        Err((step, why)) => {
            let why = fences.why(STARTING, why).await;
            let scrub = Scrub::of(made, None).and_all(&up);
            let log = match up.last() {
                Some(last) => recorder.serving.log(last, LOG_LINES).await,
                None => String::new(),
            };
            removed(fences, &up).await;
            Err(Unstarted {
                step,
                why: crate::text::plain(&scrub.text(&why)),
                log: scrub.text(&log).lines().map(crate::text::plain).collect(),
            })
        }
    }
}

/// Each of `up` taken off the engine with its fence, the last started first.
pub(super) async fn removed(fences: &Fences<'_>, up: &[Served]) {
    for served in up.iter().rev() {
        fences.removed(served).await;
    }
}
