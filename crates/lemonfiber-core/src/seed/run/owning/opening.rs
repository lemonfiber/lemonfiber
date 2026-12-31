//! The parts the household reaches that stay closed to it until lemonfiber holds them.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_contract::speaks;
use lemonfiber_manifest::{Bind, Manifest, Service};

use super::reached::Seen;
use super::standing::nobodys;
use super::unwritten::Unwritten;
use super::{coded_unless, open, ours, record_elsewhere, record_not_ours, record_ours, Ctx};
use crate::baseline::Baseline;
use crate::plugin::{Installed, Reached};
use crate::seed::run::Watched;
use crate::seed::{State, Wiring};
use crate::settings::restarting::Unrestarted;
use crate::stack::compose::Action;
use crate::wiring::{Filler, Fillers};

/// The contracts whose speaker stands in front of a part that belongs to whoever comes to
/// it first.
const FIRST_COME: [(&str, u32); 2] = [
    (claim::CAPABILITY, claim::MAJOR),
    (intake::CAPABILITY, intake::MAJOR),
];

/// Each service a part of this build's bundle runs that belongs to whoever comes to it first, as
/// that part's own adapter says by what it speaks.
static BUNDLED: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    lemonfiber_bundled::PINNED
        .iter()
        .filter_map(|one| lemonfiber_plugin::Manifest::from_toml(one.copy).ok())
        .flat_map(|manifest| manifest.services)
        .filter(|service| {
            FIRST_COME
                .iter()
                .any(|(capability, major)| speaks(&service.speaks, capability, *major))
        })
        .map(|speaker| speaker.fronts.unwrap_or(speaker.id))
        .collect()
});

/// Why a part closed to the household is not closed after all.
const STILL_REACHED: &str = "the household may still reach it, by its port or by its name";

/// Why a part open to the household is not open after all.
const UNPUBLISHED: &str = "it runs without the port the household reaches it at";

/// Why what a closed part answers on is not known.
const UNLISTED: &str = "the container engine does not say what runs, so whether the household \
                        can still reach it is not known";

/// Each service of `services` and `installed` closed to the household: each it reaches that
/// belongs to whoever comes to it first, among `fillers`, and that `baseline` does not
/// record as [`open`], and each of the stack's own that [`unspoken`] names; with each part of the
/// first claimed against an account outside the house and the adapter handed its code, reached by
/// the household or not.
pub(crate) fn unopened(
    fillers: &Fillers,
    (services, installed): (&[Service], &[Installed]),
    baseline: &Baseline,
) -> BTreeSet<String> {
    let reached = household(services, installed);
    first_come(fillers)
        .filter(|(part, _)| reached.contains(part.id.as_str()))
        .filter(|(part, speaker)| !open(baseline, &part.id, speaker.installed_at))
        .map(|(part, _)| part.id.clone())
        .chain(
            unspoken(fillers, (services, installed), baseline)
                .into_iter()
                .map(|one| one.id.clone()),
        )
        .chain(coded_unless(fillers, installed, &|part, at| {
            open(baseline, part, at)
        }))
        .collect()
}

/// [`unopened`] among `fillers`, and among every service held back too: a part whose adapter waits
/// is as closed as one whose adapter is asked.
pub(crate) fn kept_closed(
    ctx: &Ctx,
    fillers: &Fillers,
    stack: (&[Service], &[Installed]),
    baseline: &Baseline,
) -> BTreeSet<String> {
    let mut closed = unopened(fillers, stack, baseline);
    if let Some(all) = every(ctx) {
        let stack = (all.services.as_slice(), all.installed.as_slice());
        closed.extend(unopened(&all.addressed, stack, baseline));
    }
    closed
}

/// Each of the stack's own `services` the household reaches that belongs to whoever comes to it
/// first, as [`BUNDLED`] says, that none of `installed` runs in the place of and nothing among
/// `fillers` speaks for, and that `baseline` does not record as [`open`].
pub(super) fn unspoken<'a>(
    fillers: &Fillers,
    (services, installed): (&'a [Service], &'a [Installed]),
    baseline: &Baseline,
) -> Vec<&'a Service> {
    let spoken: BTreeSet<&str> = first_come(fillers)
        .map(|(part, _)| part.id.as_str())
        .collect();
    services
        .iter()
        .filter(|service| service.bind == Some(Bind::Lan))
        .filter(|service| !crate::project::moved_in_place(installed, &service.id))
        .filter(|service| BUNDLED.contains(&service.id) && !spoken.contains(service.id.as_str()))
        .filter(|service| !open(baseline, &service.id, None))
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

/// Each request service of `installed` that an adapter fronts and that is not recorded as open,
/// but each the operator declared unmanaged: one that publishes no port here.
pub(crate) fn unpublished(ctx: &Ctx, installed: &[Installed]) -> BTreeSet<String> {
    let (baseline, _) = super::super::load_baseline(ctx).starting();
    let theirs = crate::seed::run::unmanaged_here(ctx);
    installed
        .iter()
        .flat_map(|one| {
            let held = |id: &str| open(&baseline, id, one.installed_at);
            one.requested()
                .into_iter()
                .filter(|id| !held(id))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|id| !theirs.contains(id))
        .collect()
}

/// The stack's services and what is installed here, each service held back kept, with who fills
/// each ask among them; nothing where either cannot be read.
pub(super) fn every(ctx: &Ctx) -> Option<Watched> {
    let (watched, _) = crate::seed::run::read_watched(ctx).ok()?;
    Some(watched)
}

/// [`unopened`] for the stack as it stands now, each service held back kept; none where it
/// cannot be read.
pub(crate) fn unopened_now(ctx: &Ctx) -> BTreeSet<String> {
    every(ctx)
        .map(|all| {
            let (baseline, _) = super::super::load_baseline(ctx).starting();
            unopened(&all.addressed, (&all.services, &all.installed), &baseline)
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

/// Whether `baseline` was changed: each request service recorded in it that lemonfiber has
/// come to hold, as it takes the key lemonfiber minted for it and does not say that nobody
/// owns it.
pub(crate) async fn recorded_held(ctx: &Ctx, fillers: &Fillers, baseline: &mut Baseline) -> bool {
    let mut held = false;
    for (part, speaker) in request_services(fillers) {
        if ours(baseline, &part.id, speaker.installed_at) {
            continue;
        }
        let Some(requests) = crate::app::targets::requests_as_owner(ctx, speaker).await else {
            continue;
        };
        if requests.answers().await.is_ok() && !matches!(requests.owned().await, Ok(false)) {
            record_ours(baseline, (&part.id, speaker.installed_at), ctx.stamp());
            held = true;
        }
    }
    held
}

/// Whether a part is asked who owns it, by its id and that of the service speaking for it.
type Judging<'a> = &'a (dyn Fn(&str, &str) -> bool + Sync);

/// Each part the household reaches that is `judged`, that `baseline` recorded as [`open`] and
/// that says itself nobody owns it, by its id, recorded in `baseline` as not held. One whose key is
/// refused, that somebody else owns or that does not answer is left as it is recorded.
async fn recorded_lost(
    ctx: &Ctx,
    (services, installed, fillers): (&[Service], &[Installed], &Fillers),
    baseline: &mut Baseline,
    judged: Judging<'_>,
) -> Vec<String> {
    let reached = household(services, installed);
    let mut lost = Vec::new();
    for (part, speaker) in first_come(fillers).filter(|(part, speaker)| {
        reached.contains(part.id.as_str()) && judged(&part.id, &speaker.id)
    }) {
        if open(baseline, &part.id, speaker.installed_at) && nobodys(ctx, speaker).await {
            record_not_ours(baseline, &part.id, ctx.stamp());
            record_elsewhere(baseline, &part.id, false, ctx.stamp());
            lost.push(part.id.clone());
        }
    }
    lost
}

/// Whether the record was changed, each part [`recorded_lost`] finds among those `judged` written
/// down as not held; and, where that could not be written down, each such part, still open.
async fn disowned(ctx: &Ctx, judged: Judging<'_>) -> (bool, Vec<Unwritten>) {
    let Some(all) = every(ctx) else {
        return (false, Vec::new());
    };
    let (mut baseline, unread) = super::super::load_baseline(ctx).starting();
    if unread {
        return (false, Vec::new());
    }
    let fillers = &all.addressed;
    let stack = (all.services.as_slice(), all.installed.as_slice(), fillers);
    let lost = recorded_lost(ctx, stack, &mut baseline, judged).await;
    if lost.is_empty() {
        return (false, Vec::new());
    }
    let Err(why) = super::super::written_baseline(ctx, &baseline) else {
        return (true, Vec::new());
    };
    let open = lost.into_iter().map(|part| Unwritten {
        name: fillers
            .service(&part)
            .map_or_else(|| part.clone(), |one| one.name.clone()),
        why: why.to_string(),
        part,
    });
    (false, open.collect())
}

/// Close to the household each part nobody owns any more, before anything else is asked of it,
/// and take from it each way it still has to one that was closed before; how that came out, and
/// each that is open still, since that nobody owns it could not be written down. A
/// way to one closed before that is not taken yet is left to [`settled`], which says it. A part
/// that is `spared` is asked nothing, as one the command running this installed itself.
pub(crate) async fn shut(
    ctx: &Ctx,
    spared: &(dyn Fn(&str) -> bool + Sync),
) -> (Vec<Wiring>, Vec<Unwritten>) {
    if ctx.dry_run {
        return (Vec::new(), Vec::new());
    }
    let before = unopened_now(ctx);
    let (changed, unwritten) = disowned(ctx, &|part, _| !spared(part)).await;
    let mut said = Box::pin(turned(ctx, &before, false)).await;
    if !changed {
        said.retain(|one| one.state == State::Wired);
    }
    (said, unwritten)
}

/// What [`shut_among`] came to.
#[derive(Default)]
pub(crate) struct Among {
    /// How closing each came out.
    pub(crate) said: Vec<Wiring>,
    /// Each part closed then, where one of them was, which [`followed`] opens again once it is
    /// held.
    pub(crate) unopened: Option<BTreeSet<String>>,
    /// Each that is open still, since that nobody owns it could not be written down.
    pub(crate) unwritten: Vec<Unwritten>,
}

/// [`shut`] for each of `among` alone, once it answers.
pub(crate) async fn shut_among(ctx: &Ctx, among: &[String]) -> Among {
    let before = unopened_now(ctx);
    let judged = |part: &str, speaker: &str| among.iter().any(|one| one == part || one == speaker);
    let (changed, unwritten) = disowned(ctx, &judged).await;
    if !changed {
        return Among {
            unwritten,
            ..Among::default()
        };
    }
    Among {
        said: Box::pin(turned(ctx, &before, false)).await,
        unopened: Some(unopened_now(ctx)),
        unwritten,
    }
}

/// Each part lemonfiber holds now recorded so, and each brought to how it stands recorded, as
/// [`followed`] says.
pub(crate) async fn settled(ctx: &Ctx, before: &BTreeSet<String>) -> Vec<Wiring> {
    if let (false, Some((_, _, fillers))) = (ctx.dry_run, crate::seed::run::managed(ctx)) {
        let (mut baseline, unread) = super::super::load_baseline(ctx).starting();
        if !unread && recorded_held(ctx, &fillers, &mut baseline).await {
            super::super::save_baseline(ctx, &baseline);
        }
    }
    Box::pin(followed(ctx, before)).await
}

/// Each part opened or closed to the household since `before` was read, each closed one it can
/// reach all the same and each open one that runs without its port, brought to how it is
/// recorded with the proxy, and how that came out.
pub(crate) async fn followed(ctx: &Ctx, before: &BTreeSet<String>) -> Vec<Wiring> {
    Box::pin(turned(ctx, before, true)).await
}

/// `said` first, each part said again in `later` as that says it.
pub(crate) fn joined(mut said: Vec<Wiring>, later: Vec<Wiring>) -> Vec<Wiring> {
    said.retain(|one| later.iter().all(|last| last.connection != one.connection));
    said.extend(later);
    said
}

/// What [`followed`] does; where not `opening`, leaving each open part without its port as it
/// is. Where the engine does not say what runs, each closed part is said to be one nobody can
/// tell of.
async fn turned(ctx: &Ctx, before: &BTreeSet<String>, opening: bool) -> Vec<Wiring> {
    let now = unopened_now(ctx);
    if ctx.dry_run || (!opening && now.is_empty()) {
        return Vec::new();
    }
    let Some(seen) = Seen::now(ctx).await else {
        return Vec::new();
    };
    let mut owed: BTreeSet<String> = now.symmetric_difference(before).cloned().collect();
    owed.extend(seen.still_reached(ctx, &now).await);
    if seen.unlisted() {
        owed.extend(now.iter().cloned());
    }
    if opening {
        owed.extend(seen.unpublished(&now));
    }
    if owed.is_empty() {
        return Vec::new();
    }
    let parts: Vec<String> = (owed.iter().map(String::as_str))
        .chain(seen.proxy())
        .map(str::to_owned)
        .collect();
    let brought = rebrought(ctx, &parts).await;
    let routed = match Box::pin(super::super::fronting::refront(ctx)).await {
        None => super::super::following::unasked(ctx, front::CAPABILITY, front::MAJOR)
            .await
            .map(|(reason, _)| State::Skipped { reason }),
        routed => routed,
    };
    let shown = Box::pin(super::super::showing::reshow(ctx)).await;
    let state = came_to(brought, routed, shown);
    let after = Seen::now(ctx).await;
    let after = after.as_ref().unwrap_or(&seen);
    let (reached, unpublished) = (
        after.still_reached(ctx, &now).await,
        after.unpublished(&now),
    );
    let wirings = owed.iter().map(|id| {
        let left = if after.unlisted() && now.contains(id) {
            Some(UNLISTED)
        } else if reached.contains(id) {
            Some(STILL_REACHED)
        } else {
            unpublished.contains(id).then_some(UNPUBLISHED)
        };
        let came = match (&state, left) {
            (State::Wired, Some(left)) => State::Failed {
                detail: left.to_owned(),
            },
            _ => state.clone(),
        };
        Wiring::settled(turning(seen.called(id), now.contains(id)), came)
    });
    crate::app::engine::first::withheld::wirings(ctx, wirings.collect())
}

/// Each of `parts` that runs on another entry than the project gives it now brought up on that,
/// the project written first.
///
/// # Errors
///
/// [`Unrestarted`], where the project could not be written or a part did not come up.
async fn rebrought(ctx: &Ctx, parts: &[String]) -> Result<(), Unrestarted> {
    let stopping = Action::Stop(parts.to_vec());
    Box::pin(crate::app::engine::invocation(ctx, &[], &stopping))
        .await
        .map_err(|refused| Unrestarted::Refused(crate::app::engine::worded(&refused)))?;
    let mut named = Vec::new();
    for one in parts {
        if crate::app::project::outdated(ctx, one).await {
            named.push(one.clone());
        }
    }
    if named.is_empty() {
        return Ok(());
    }
    Box::pin(crate::settings::restarting::brought_up(ctx, &named, &[])).await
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
pub(super) fn turning(name: &str, closed: bool) -> String {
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
