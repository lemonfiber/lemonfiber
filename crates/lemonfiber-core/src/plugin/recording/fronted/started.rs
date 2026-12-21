//! Every container a fronted run serves started inside the run's fences, the siblings
//! first, and the upstream and the adapter waited on until each answers.

use std::sync::Arc;

use lemonfiber_contract::Contracted;

use super::super::addressed::Addressed;
use super::super::discovering::Discovering;
use super::super::fenced::Fences;
use super::super::joined;
use super::super::served::{answering, healthy};
use super::super::Recorder;
use super::preparing::Prepared;
use super::rehearsing::{rehearsed, REHEARSAL};
use super::{Asking, Faulted, Fronting};
use crate::fence::Pass;
use crate::plugin::container::LOOPBACK;
use crate::plugin::standing_in::Stood;
use crate::ports::http::Http;
use crate::ports::serving::{Serve, Served};

/// The step starting the adapter's container.
const ADAPTER: &str = "adapter's container";

/// The run's fences readied for each of `prepared`'s siblings, `serve`, its rehearsal and
/// the adapter served apart from it, letting through to `passes` and each of `stood` they
/// reach, and `serve` started inside its own after the siblings: the fences, `serve` and each sibling; or the fault
/// and the last lines a sibling wrote, with every fence and the run's network removed.
pub(super) async fn fenced<'a>(
    recorder: Recorder<'a>,
    prepared: &Prepared<'_>,
    (serve, rehearsal, apart): (&Serve, Option<&Serve>, Option<&Serve>),
    (passes, stood, discovered): (&[Pass], &[Stood], &[Discovering]),
) -> Result<(Fences<'a>, Served, Vec<Served>), (Faulted, Vec<String>)> {
    let names: Vec<&str> = prepared
        .siblings
        .iter()
        .map(|(_, sibling)| sibling)
        .chain([serve])
        .chain(rehearsal)
        .chain(apart)
        .map(|one| one.alias.as_str())
        .collect();
    let fences = Fences::readied(recorder, &names, passes, (stood, discovered))
        .await
        .map_err(|(step, why)| (Faulted::new(step, why, Vec::new()), Vec::new()))?;
    match joined::started_after(recorder, &fences, &prepared.siblings, serve, &prepared.made).await
    {
        Ok((served, joined)) => Ok((fences, served, joined)),
        Err(unstarted) => {
            fences.ended().await;
            Err((
                Faulted::new(unstarted.step, unstarted.why, Vec::new()),
                unstarted.log,
            ))
        }
    }
}

/// The adapter's rehearsal sibling started beside `served` from `rehearsal`, and the
/// container the adapter answers in: `served` itself, or `apart` started beside it where
/// the adapter is served apart from its upstream; the step and why where either did not
/// come up.
pub(super) async fn came_up(
    recorder: Recorder<'_>,
    fences: &Fences<'_>,
    adapter: Fronting<'_>,
    (rehearsal, apart): (Option<&Serve>, Option<&Serve>),
    served: &Served,
) -> (Option<Served>, Result<Served, (&'static str, String)>) {
    let (sibling, unrehearsed) = rehearsed(recorder, fences, adapter, rehearsal, served).await;
    let beside = match (unrehearsed, apart) {
        (Some(why), _) => Err((REHEARSAL, why)),
        (None, None) => Ok(served.clone()),
        (None, Some(apart)) => fences
            .started(apart, Some(served))
            .await
            .map_err(|why| (ADAPTER, why)),
    };
    (sibling, beside)
}

/// Where the adapter is asked, and through what.
pub(super) struct Reached {
    /// The adapter's address on the loopback interface.
    pub(super) base: String,
    /// A transport to it.
    pub(super) adapter: Arc<dyn Http>,
    /// It, asked over its contracts under the plugin's key.
    pub(super) asked: Contracted,
    /// A transport to the upstream, addressed as the stack addresses it.
    pub(super) upstream: Arc<dyn Http>,
}

impl Asking<'_> {
    /// The upstream healthy and the adapter ready, and where each is asked; or the step
    /// that failed and why. An upstream that runs only at the times its schedule names is
    /// not running, so its health is not waited on.
    pub(super) async fn ready(&self) -> Result<Reached, (&'static str, String)> {
        let upstream = Addressed::to(
            self.recorder.transport.opened(),
            LOOPBACK,
            super::super::settled::inside(self.upstream),
        );
        let serving = self.recorder.serving;
        if self.upstream.fields.schedule.is_none() {
            healthy(
                serving,
                upstream.as_ref(),
                self.health,
                self.served,
                self.recorder.patience,
            )
            .await
            .map_err(|why| ("health", why))?;
        }
        let adapter = self.recorder.transport.opened();
        let base = self
            .fronting
            .contract
            .or(self.fronting.port)
            .map(|port| format!("http://{LOOPBACK}:{port}"))
            .ok_or((
                "adapter's health",
                "it publishes no port, so nothing can ask it".to_owned(),
            ))?;
        let asked = self.contracted(Arc::clone(&adapter), &base);
        answering(serving, &asked, self.fronting, self.recorder.patience)
            .await
            .map_err(|why| ("adapter's health", why))?;
        Ok(Reached {
            base,
            adapter,
            asked,
            upstream,
        })
    }
}
