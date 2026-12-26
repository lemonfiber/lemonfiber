//! The adapter's rehearsal sibling, where it names one: served beside the upstream from
//! its own pin and waited on until healthy.

use super::super::addressed::Addressed;
use super::super::fenced::Fences;
use super::super::served::healthy;
use super::super::settled::{inside, settled_as};
use super::super::Recorder;
use super::preparing::Prepared;
use super::serving::operator;
use super::Fronting;
use crate::plugin::container::LOOPBACK;
use crate::ports::serving::{Serve, Served};

/// The adapter's rehearsal sibling, where it names one apart from its upstream: run as the
/// upstream runs, from its own pin, with its own copy and the upstream's library, reaching
/// whatever the upstream reaches.
pub(super) fn rehearsal(
    adapter: Fronting<'_>,
    prepared: &Prepared<'_>,
    reaching: &[String],
) -> Option<Serve> {
    let (_, sibling) = adapter.rehearsal?;
    let copy = prepared.rehearsal.as_ref()?;
    let settled = settled_as(sibling, copy, prepared.data.as_deref(), &operator(prepared));
    Some(Serve {
        reaching: reaching.to_vec(),
        env: settled
            .env
            .iter()
            .chain(&prepared.settings.rehearsal)
            .cloned()
            .collect(),
        ..settled
    })
}

/// The step starting the adapter's rehearsal sibling.
pub(super) const REHEARSAL: &str = "rehearsal's container";

/// The adapter's rehearsal sibling started inside its fence beside `served` from
/// `rehearsal` and waited on until healthy, where it names one: the sibling where it
/// started, and why it is not ready where it is not.
pub(super) async fn rehearsed(
    recorder: Recorder<'_>,
    fences: &Fences<'_>,
    adapter: Fronting<'_>,
    rehearsal: Option<&Serve>,
    served: &Served,
) -> (Option<Served>, Option<String>) {
    let (Some(serve), Some((service, placed))) = (rehearsal, adapter.rehearsal) else {
        return (None, None);
    };
    let sibling = match fences.started(serve, Some(served)).await {
        Ok(sibling) => sibling,
        Err(why) => return (None, Some(why)),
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
    (Some(sibling), unready)
}
