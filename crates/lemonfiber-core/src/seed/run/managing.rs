//! What a caller that only reads the wirings lemonfiber manages gathers of them: the
//! household's telling and each curator's download clients, with what lemonfiber last
//! recorded for each.

use std::path::Path;

use super::{curators, load_baseline, reading, wanted_clients, Kept, Loaded};
use crate::app::Ctx;

/// The request service to ask about the household's telling, and what lemonfiber
/// last recorded setting it to, under the id of the service its adapter fronts.
///
/// Both or neither: a stack with no request service has nothing to ask, and a
/// baseline that was never formed leaves the recorded value absent — which the check
/// reads as nobody having set this rather than as a value to have drifted from.
pub(crate) async fn managed_telling(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
) -> (
    Option<std::sync::Arc<dyn crate::ports::service::Requests>>,
    Option<crate::baseline::Record>,
) {
    let Some(filler) = crate::app::targets::request_service(fillers) else {
        return (None, None);
    };
    let requests = crate::app::targets::requests_as_owner(ctx, filler)
        .await
        .map(|requests| requests as std::sync::Arc<dyn crate::ports::service::Requests>);
    let recorded = match load_baseline(ctx) {
        Loaded::Formed(baseline) => baseline
            .entry(
                &fillers.fronted_by(filler).unwrap_or(filler).id,
                crate::seed::TELLING,
            )
            .cloned(),
        Loaded::Fresh | Loaded::Lost => None,
    };
    (requests, recorded)
}

/// The download-client wirings lemonfiber manages, as a caller that only reads them needs
/// them: each curator, the clients lemonfiber would write there, and what it last recorded
/// for each.
///
/// Here rather than where it is used, so the read-only half of drift and the writing half
/// gather their inputs the same way. A diagnosis that worked out the wanted clients for
/// itself would be a second opinion about what lemonfiber intends, and the two would drift
/// apart exactly where an operator most needs them not to.
///
/// Nothing where the baseline could not be read. A record that is there but unreadable
/// cannot tell an operator's edit from lemonfiber's own value, and reporting drift against
/// a baseline that is not there would call every wiring in the stack an edit.
pub(crate) async fn managed_wirings(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[crate::plugin::Installed],
    project: Option<&Path>,
) -> Vec<crate::doctor::wiring::Managed> {
    let Loaded::Formed(baseline) = load_baseline(ctx) else {
        return Vec::new();
    };
    let (fillers, held) = reading(ctx, manifest, installed, project).await;
    let kept = Kept::read(ctx, &fillers).await;
    let mut managed = Vec::new();
    for curator in curators(&fillers) {
        let clients = wanted_clients(curator, &fillers, &held, &kept)
            .into_iter()
            .map(|want| crate::doctor::wiring::Wired {
                recorded: baseline
                    .entry(curator.name(), &crate::seed::client_field(&want))
                    .cloned(),
                want,
            })
            .collect();
        managed.push(crate::doctor::wiring::Managed {
            id: curator.id().to_owned(),
            name: curator.name().to_owned(),
            asked: curator.client(ctx).await.map(|adapter| {
                std::sync::Arc::new(adapter) as std::sync::Arc<dyn crate::ports::service::Client>
            }),
            clients,
        });
    }
    managed
}
