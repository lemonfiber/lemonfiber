//! The parts the household reaches that stay closed to it until lemonfiber holds them.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_manifest::{Bind, Manifest, Service};

use super::{kept_off, ours, record_not_ours, record_ours, Ctx};
use crate::baseline::Baseline;
use crate::plugin::{Installed, Reached};
use crate::seed::{State, Wiring};
use crate::settings::restarting::Unrestarted;
use crate::wiring::{Filler, Fillers};

/// The contracts whose speaker stands in front of a part that belongs to whoever comes to
/// it first.
const FIRST_COME: [(&str, u32); 2] = [
    (claim::CAPABILITY, claim::MAJOR),
    (intake::CAPABILITY, intake::MAJOR),
];

/// Each service of `services` and `installed` closed to the household: each it reaches that
/// belongs to whoever comes to it first, among `fillers`, and that `baseline` does not
/// record lemonfiber holding, and each [`kept_off`] it.
pub(crate) fn unopened(
    fillers: &Fillers,
    (services, installed): (&[Service], &[Installed]),
    baseline: &Baseline,
) -> BTreeSet<String> {
    let reached = household(services, installed);
    first_come(fillers)
        .filter(|(part, _)| reached.contains(part.id.as_str()))
        .filter(|(part, speaker)| !ours(baseline, &part.id, speaker.installed_at))
        .map(|(part, _)| part.id.clone())
        .chain(kept_off(fillers, installed, baseline))
        .collect()
}

/// Each part among `fillers` that belongs to whoever comes to it first, with the service
/// speaking for it.
pub(super) fn first_come(fillers: &Fillers) -> impl Iterator<Item = (&Filler, &Filler)> {
    fillers
        .services()
        .filter(|speaker| {
            FIRST_COME
                .iter()
                .any(|(capability, major)| speaker.contracted(capability, *major))
        })
        .map(|speaker| (fillers.fronted_by(speaker).unwrap_or(speaker), speaker))
}

/// [`unopened`] for `manifest`'s services and `installed` as the baseline stands, but each the
/// operator declared unmanaged: lemonfiber never comes to hold one, so who reaches it is
/// theirs to say.
pub(crate) fn unopened_here(
    ctx: &Ctx,
    fillers: &Fillers,
    (manifest, installed): (&Manifest, &[Installed]),
) -> BTreeSet<String> {
    let (baseline, _) = super::super::load_baseline(ctx).starting();
    let theirs = super::super::unmanaged(ctx, manifest, installed);
    unopened(fillers, (&manifest.services, installed), &baseline)
        .difference(&theirs)
        .cloned()
        .collect()
}

/// [`unopened`] for the stack as it stands now; none where it cannot be read.
pub(crate) fn unopened_now(ctx: &Ctx) -> BTreeSet<String> {
    crate::seed::run::managed(ctx)
        .map(|(services, installed, fillers)| {
            let (baseline, _) = super::super::load_baseline(ctx).starting();
            unopened(&fillers, (&services, &installed), &baseline)
        })
        .unwrap_or_default()
}

/// Whether the request service the household asks through is closed to it.
pub(crate) fn requests_closed(ctx: &Ctx) -> bool {
    crate::seed::run::managed(ctx).is_some_and(|(_, _, fillers)| {
        let closed = unopened_now(ctx);
        crate::app::targets::request_service(&fillers).is_some_and(|speaker| {
            closed.contains(&fillers.fronted_by(speaker).unwrap_or(speaker).id)
        })
    })
}

/// Each filler of `request.intake` among `fillers`, with the part it stands in front of.
fn request_services(fillers: &Fillers) -> impl Iterator<Item = (&Filler, &Filler)> {
    fillers
        .services()
        .filter(|one| one.contracted(intake::CAPABILITY, intake::MAJOR))
        .map(|speaker| (fillers.fronted_by(speaker).unwrap_or(speaker), speaker))
}

/// Record in `baseline` each request service lemonfiber has come to hold: each that takes
/// the key lemonfiber minted for it.
pub(crate) async fn recorded_held(ctx: &Ctx, fillers: &Fillers, baseline: &mut Baseline) {
    for (part, speaker) in request_services(fillers) {
        if ours(baseline, &part.id, speaker.installed_at) {
            continue;
        }
        let Some(requests) = crate::app::targets::requests_as_owner(ctx, speaker).await else {
            continue;
        };
        if requests.answers().await.is_ok() {
            record_ours(baseline, (&part.id, speaker.installed_at), ctx.stamp());
        }
    }
}

/// Whether `baseline` was changed: each request service it records as lemonfiber's that
/// says itself nobody owns it recorded as not held. One whose key is refused, that somebody
/// else owns or that does not answer is left as it is recorded.
async fn recorded_lost(ctx: &Ctx, fillers: &Fillers, baseline: &mut Baseline) -> bool {
    let mut lost = false;
    for (part, speaker) in request_services(fillers) {
        if !ours(baseline, &part.id, speaker.installed_at) {
            continue;
        }
        let Some(requests) = crate::app::targets::requests_as_owner(ctx, speaker).await else {
            continue;
        };
        if matches!(requests.owned().await, Ok(false)) {
            record_not_ours(baseline, &part.id, ctx.stamp());
            lost = true;
        }
    }
    lost
}

/// Close to the household each request service nobody owns any more, before anything else is
/// asked of it, and say how that came out.
pub(crate) async fn shut(ctx: &Ctx) -> Vec<Wiring> {
    if ctx.dry_run {
        return Vec::new();
    }
    let Some((_, _, fillers)) = crate::seed::run::managed(ctx) else {
        return Vec::new();
    };
    let before = unopened_now(ctx);
    let (mut baseline, unread) = super::super::load_baseline(ctx).starting();
    if unread || !recorded_lost(ctx, &fillers, &mut baseline).await {
        return Vec::new();
    }
    super::super::save_baseline(ctx, &baseline);
    Box::pin(followed(ctx, &before)).await
}

/// Each part opened or closed to the household since `before` was read, and the proxy where
/// it publishes a port or a name for one, brought up on the project as it stands now where
/// it runs on another, and how that came out.
pub(crate) async fn followed(ctx: &Ctx, before: &BTreeSet<String>) -> Vec<Wiring> {
    if ctx.dry_run {
        return Vec::new();
    }
    let now = unopened_now(ctx);
    let turned: Vec<String> = now.symmetric_difference(before).cloned().collect();
    if turned.is_empty() {
        return Vec::new();
    }
    let proxy = super::super::fronting::proxying(ctx);
    let mut named = Vec::new();
    for one in turned.iter().chain(&proxy) {
        if crate::app::project::outdated(ctx, one).await {
            named.push(one.clone());
        }
    }
    let brought = if named.is_empty() {
        Ok(())
    } else {
        Box::pin(crate::settings::restarting::brought_up(ctx, &named, &[])).await
    };
    let routed = Box::pin(super::super::fronting::refront(ctx)).await;
    let shown = Box::pin(super::super::showing::reshow(ctx)).await;
    let state = came_to(brought, routed, shown);
    let fillers = crate::seed::run::managed(ctx).map(|(_, _, fillers)| fillers);
    turned
        .iter()
        .map(|id| {
            let name = fillers
                .as_ref()
                .and_then(|fillers| fillers.service(id))
                .map_or(id.as_str(), |one| one.name.as_str());
            Wiring::settled(turning(name, now.contains(id)), state.clone())
        })
        .collect()
}

/// What opening or closing a part came to: the first of bringing it up, handing the proxy its
/// routes and showing it on the dashboard that did not come through.
pub(crate) fn came_to(
    brought: Result<(), Unrestarted>,
    routed: Option<State>,
    shown: Option<State>,
) -> State {
    match (brought, routed, shown) {
        (Err(why), ..) => State::Failed { detail: why.said() },
        (
            Ok(()),
            Some(
                unrouted @ (State::Failed { .. }
                | State::Skipped { .. }
                | State::Refused { .. }
                | State::Unmatched { .. }),
            ),
            _,
        ) => unrouted,
        (Ok(()), _, Some(unshown @ State::Failed { .. })) => unshown,
        (Ok(()), ..) => State::Wired,
    }
}

/// What the report calls a part opened to the household, or closed to it.
fn turning(name: &str, closed: bool) -> String {
    if closed {
        format!("{name} closed to the household")
    } else {
        format!("{name} open to the household")
    }
}

/// Each service the household reaches, by a port of its own or by a name.
pub(super) fn household<'a>(
    services: &'a [Service],
    installed: &'a [Installed],
) -> BTreeSet<&'a str> {
    services
        .iter()
        .filter(|service| service.bind == Some(Bind::Lan))
        .filter(|service| !crate::project::moved_in_place(installed, &service.id))
        .map(|service| service.id.as_str())
        .chain(
            installed
                .iter()
                .flat_map(|plugin| &plugin.services)
                .filter(|placed| {
                    placed
                        .reached
                        .as_ref()
                        .and_then(Reached::hostname)
                        .is_some()
                })
                .map(|placed| placed.service.as_str()),
        )
        .collect()
}
