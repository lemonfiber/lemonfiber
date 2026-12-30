//! What a start does with each service it reaches that the stack held back until the
//! operator gave what it waits for, that is owed a proof, or that is a part claimed over
//! `owner.claim`: whatever starts it, a part nobody holds is claimed as soon as it answers
//! and stopped again where it cannot be, and the proofs owed what is left are asked.
//!
//! A part held back is not running when install's first run claims, so the start that
//! first runs it is the first that can. A part nobody claimed answers whoever on the
//! network registers first, so no start leaves one running. A part lemonfiber's record
//! says it holds whose holder the start cannot check is left running, and said so.

use std::collections::BTreeSet;

use super::recreated::Containers;
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::{FirstStart, Unchecked, Unclaimed, Unstopped};
use crate::seed::run::owning;
use crate::seed::{State, Wiring};
use crate::stack::compose::Action;
use lemonfiber_manifest::Manifest;

mod ready;
mod refusing;
pub(crate) mod withheld;

pub(crate) use refusing::{carried, refusal, refused};

/// What first starting each service held back or owed a proof that runs now came to,
/// where its container runs, is paused or is restarting now and the start reached it: the
/// start `addressed` it, `before` held no container of it, or, where `before` could not
/// say or held it paused or restarting, its adapter does not answer that its part is held.
/// Each part, with the adapter in front of it, is waited on within install's patience
/// until it answers its health and the adapter says its upstream answers, and claimed as
/// soon as it does, whatever else is still starting; one whose wait runs out is stopped
/// again at once, but one the baseline records as lemonfiber's, whose adapter is asked
/// once who holds it: claimed as any other where it answers for certain, and left running,
/// said unchecked, where it does not. Each part that could not be claimed is stopped again with
/// what started with it, and each proof owed what is left running is asked. A part that
/// ran unclaimed, was stopped unclaimed, or is found open where it was claimed before, is
/// claimed again by the next start of it.
///
/// Where what is held back cannot be read, each service the start addressed that was not
/// running before it is taken as unclaimed and stopped again, saying why; where what runs
/// cannot be read, each service held back or owed that the start reached is asked.
pub(crate) async fn started(ctx: &Ctx, before: &Containers, addressed: &[String]) -> FirstStart {
    halting(ctx, before, addressed).await.0
}

/// What [`started`] came to, and each service it stopped again: each a stop addressed,
/// and each the engine, asked after a stop, said had stopped of those running when the
/// start ended.
pub(crate) async fn halting(
    ctx: &Ctx,
    before: &Containers,
    addressed: &[String],
) -> (FirstStart, BTreeSet<String>) {
    let mut opened = crate::app::plugins::cut_off::said(ctx).await;
    opened.extend(crate::seed::run::left::brought_up(ctx, before).await);
    opened.extend(Box::pin(owning::shut(ctx, &|part| before.installed(part))).await);
    let unopened = owning::unopened_now(ctx);
    let mut addressed = addressed.to_vec();
    addressed.extend(uncoded(ctx, before));
    let (mut first, halted) = judged(ctx, before, &addressed).await;
    opened.append(&mut first.opened);
    first.opened = owning::joined(opened, Box::pin(owning::settled(ctx, &unopened)).await);
    first.unowned = owning::unowned_here(ctx, owning::Asking::BesideTheClaimed).await;
    let held = withheld::held(ctx);
    (withheld::first_start(held.as_deref(), first), halted)
}

/// `first`, `before` holding what the engine held before the start, once everything it started has
/// settled: each part that says now that nobody owns it closed to the household, each lemonfiber
/// holds now opened to it, and how each it does not hold for certain stands then.
pub(crate) async fn answered(ctx: &Ctx, before: &Containers, mut first: FirstStart) -> FirstStart {
    let closed = Box::pin(owning::shut(ctx, &|part| before.installed(part))).await;
    let unopened = owning::unopened_now(ctx);
    let opened = Box::pin(owning::settled(ctx, &unopened)).await;
    first.opened = owning::joined(owning::joined(first.opened, closed), opened);
    first.unowned = owning::unowned_here(ctx, owning::Asking::BesideTheClaimed).await;
    first
}

/// Each service held back until the code its part is claimed with is entered that `before`, or
/// the engine now, may hold running all the same: judged with what a start addressed, so none
/// runs on unclaimed.
fn uncoded(ctx: &Ctx, before: &Containers) -> Vec<String> {
    crate::settings::run::uncoded(ctx)
        .into_iter()
        .filter(|service| !before.installed(service) && (before.unread() || before.live(service)))
        .collect()
}

/// Each part that runs while the code its claim takes is still waited for, judged as a start
/// judges one it addressed: claimed, where the operator enters the code or its adapter says
/// somebody holds it, or stopped again; how each stands.
pub(crate) async fn uncoded_judged(ctx: &Ctx) -> Vec<Wiring> {
    let now = Containers::read(ctx).await;
    let running = uncoded(ctx, &now);
    if ctx.dry_run || running.is_empty() {
        return Vec::new();
    }
    let (first, _) = Box::pin(judged(ctx, &now, &running)).await;
    let unstopped = first.unstopped;
    let unclaimed = first.unclaimed.into_iter().map(|one| {
        let left = unstopped.iter().find(|left| left.service == one.service);
        let detail = left.map_or_else(
            || format!("{}, so lemonfiber stopped it again", one.why),
            |left| {
                format!(
                    "{}, and stopping it again failed: {}",
                    one.why, left.because
                )
            },
        );
        Wiring::settled(format!("{} claimed", one.service), State::Failed { detail })
    });
    first.claimed.into_iter().chain(unclaimed).collect()
}

/// What [`halting`] came to, before anything is withheld from it.
async fn judged(
    ctx: &Ctx,
    before: &Containers,
    addressed: &[String],
) -> (FirstStart, BTreeSet<String>) {
    match (firsts(ctx), Containers::listed(ctx).await) {
        (Ok((manifest, firsts, claimable)), Ok(now)) => {
            let claimable = claimable.unwrap_or_else(|_| unread(before, addressed));
            let live =
                |set: BTreeSet<String>| set.into_iter().filter(|one| now.live(one)).collect();
            let candidates = (live(firsts), live(claimable));
            let (started, unasked, revoked) = reached(ctx, before, addressed, candidates).await;
            let (mut first, mut halted) =
                ready::claimed_as_ready(ctx, &manifest, (&started, &revoked), &now).await;
            halted.extend(first.stopped.iter().cloned());
            halted.extend(stop_again(ctx, &mut first, unasked).await);
            (first, halted)
        }
        (Ok((_, firsts, claimable)), Err(_)) => {
            let claimable = claimable.unwrap_or_else(|_| unread(before, addressed));
            let candidates = (
                firsts.into_iter().collect(),
                claimable.into_iter().collect(),
            );
            let (started, unasked, revoked) = reached(ctx, before, addressed, candidates).await;
            let mut first = ran(ctx, (&started, &revoked)).await;
            let halted = stop_again(ctx, &mut first, unasked).await;
            (first, halted.into_iter().collect())
        }
        (Err(why), _) => {
            let unread: Vec<String> = unread(before, addressed).into_iter().collect();
            let mut first = FirstStart::default();
            let unclaimed = unknown(
                &unread,
                &format!("whether it is held back could not be read: {why}"),
            );
            let halted = stop_again(ctx, &mut first, unclaimed).await;
            (first, halted.into_iter().collect())
        }
    }
}

/// Each of `firsts` a start that `addressed` some services reached, `before` holding what
/// the engine held before it, none the command running the start installed before it:
/// each it addressed, and each with no container before it;
/// none that was running; and, where the engine could not say what it held or one was
/// paused or restarting, each but those whose adapter answers that lemonfiber or somebody
/// else holds its part, the claim then judging each as it judges every other. Each of
/// `claimable` the start reached is judged whatever the record says of it: as those last
/// are where it was there before the start or what was there could not be read, and once
/// it answered its health where the start brought it up. `claimable` is each part claimed
/// over `owner.claim`, or, where what is claimed could not be read, each service the start
/// addressed that was not running before it. Beside them,
/// each of those judged so left unclaimed, where what is installed could not be read to
/// ask.
async fn reached(
    ctx: &Ctx,
    before: &Containers,
    addressed: &[String],
    (firsts, claimable): (Vec<String>, Vec<String>),
) -> (Vec<String>, Vec<Unclaimed>, Vec<String>) {
    let reaching = |one: &String| {
        !before.installed(one) && (addressed.contains(one) || before.unread() || !before.ran(one))
    };
    let sure = |one: &String| addressed.contains(one) || !(before.unread() || before.live(one));
    let (mut sure, mut unsure): (Vec<String>, Vec<String>) =
        firsts.into_iter().filter(reaching).partition(sure);
    let judged: Vec<String> = claimable
        .into_iter()
        .filter(|one| reaching(one) && !sure.contains(one) && !unsure.contains(one))
        .collect();
    let (there, brought): (Vec<String>, Vec<String>) = judged
        .into_iter()
        .partition(|one| before.unread() || before.live(one));
    sure.extend(brought);
    unsure.extend(there);
    match crate::seed::run::owning::held_among(ctx, &unsure).await {
        Ok((held, revoked)) => (
            sure.into_iter()
                .chain(unsure.into_iter().filter(|one| !held.contains(one)))
                .collect(),
            Vec::new(),
            revoked,
        ),
        Err(why) => (
            sure,
            unknown(&unsure, &format!("who holds it could not be asked: {why}")),
            Vec::new(),
        ),
    }
}

/// What a start of `services` would ask, said and asked of nothing, whatever `ctx` is:
/// each claim in front of each of them that is held back or owed a proof, and each proof
/// owed; why it cannot say, where what is held back cannot be read.
pub(crate) async fn rehearsed(ctx: &Ctx, services: &[String]) -> FirstStart {
    let ctx = &ctx.clone().rehearsing();
    let first = match firsts(ctx) {
        Ok((_, firsts, _)) => {
            let started: Vec<String> = firsts
                .into_iter()
                .filter(|service| services.contains(service))
                .collect();
            ran(ctx, (&started, &[])).await
        }
        Err(why) => FirstStart {
            unasked: Some(why),
            ..FirstStart::default()
        },
    };
    withheld::first_start(withheld::held(ctx).as_deref(), first)
}

/// The stack; each service whose start is a first start where it was not running: each
/// the stack holds back while the operator has given nothing, and each owed a proof; and
/// each part claimed over `owner.claim`, whose start is judged by who holds it, or why
/// those could not be read. Why not, where the stack or the record of what is installed
/// cannot be read.
fn firsts(ctx: &Ctx) -> Result<Firsts, String> {
    let manifest = ctx
        .stack
        .manifest()
        .map_err(|failure| format!("the stack could not be read: {failure}"))?;
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .map_err(|problem| problem.summary)?;
    let mut firsts: BTreeSet<String> = crate::settings::run::holdable(ctx, &manifest, &installed)
        .into_iter()
        .collect();
    firsts.extend(
        installed
            .iter()
            .flat_map(crate::plugin::Installed::owed_proofs)
            .filter_map(|proof| proof.of),
    );
    let claimable = crate::seed::run::owning::claimable_parts(ctx)
        .map(|claimable| claimable.into_iter().collect());
    Ok((manifest, firsts, claimable))
}

/// The stack, each service held back or owed a proof, and each part claimed over
/// `owner.claim`, or why those could not be read.
type Firsts = (Manifest, BTreeSet<String>, Result<BTreeSet<String>, String>);

/// Each service `addressed` that `before` did not hold running, none the command running
/// the start installed before it.
fn unread(before: &Containers, addressed: &[String]) -> BTreeSet<String> {
    addressed
        .iter()
        .filter(|service| !before.ran(service) && !before.installed(service))
        .cloned()
        .collect()
}

/// Each of `services` unclaimed for `why`, by no adapter that could be named.
fn unknown(services: &[String], why: &str) -> Vec<Unclaimed> {
    services
        .iter()
        .map(|service| Unclaimed {
            service: service.clone(),
            adapter: None,
            why: why.to_owned(),
        })
        .collect()
}

/// The routine every first start of `started` runs once each answered its health: claim
/// in front of them, stop again each part not claimed with what started with it, and ask
/// the proofs owed what is left. A rehearsal names each claim and each proof and asks none.
async fn ran(ctx: &Ctx, (started, revoked): (&[String], &[String])) -> FirstStart {
    let mut first = FirstStart::default();
    if started.is_empty() {
        return first;
    }
    let stopped = claimed(ctx, &mut first, started, (None, revoked)).await;
    if ctx.dry_run {
        first.proved = crate::app::plugins::owing::owed(ctx, started);
        return first;
    }
    let left = left(started, &stopped, &first);
    proved(ctx, &mut first, &left).await;
    first
}

/// Each of `started` a proof may be asked of once `first` judged its claims: none the
/// stops `halted`, none left unclaimed or in front of one, and none a stop left running.
fn left(started: &[String], halted: &[String], first: &FirstStart) -> Vec<String> {
    let unjudged: BTreeSet<&String> = first
        .unclaimed
        .iter()
        .flat_map(|one| std::iter::once(&one.service).chain(one.adapter.as_ref()))
        .chain(first.unstopped.iter().map(|one| &one.service))
        .chain(halted)
        .collect();
    started
        .iter()
        .filter(|service| !unjudged.contains(service))
        .cloned()
        .collect()
}

/// Each claim in front of `started` asked, or skipped where `unready` says why they did
/// not come up, each of `revoked` taken as not lemonfiber's, recorded in `first`, and each
/// part not claimed stopped again with what started with it: every service the stop
/// reached. A rehearsal stops nothing.
async fn claimed(
    ctx: &Ctx,
    first: &mut FirstStart,
    started: &[String],
    asking: (Option<&str>, &[String]),
) -> Vec<String> {
    let unclaimed: Vec<Unclaimed> =
        match crate::seed::run::owning::claimed_at_start(ctx, started, asking).await {
            Ok(mut asked) => {
                first.claimed.extend(
                    asked
                        .iter_mut()
                        .flat_map(|one| std::mem::take(&mut one.beside)),
                );
                let unclaimed = asked
                    .iter()
                    .filter_map(|one| {
                        one.unheld().map(|why| Unclaimed {
                            service: one.part.clone(),
                            adapter: Some(one.adapter.clone()),
                            why,
                        })
                    })
                    .collect();
                let (unchecked, asked): (Vec<_>, Vec<_>) =
                    asked.into_iter().partition(|one| one.unchecked().is_some());
                first
                    .unchecked
                    .extend(unchecked.into_iter().filter_map(|one| {
                        one.unchecked().map(|why| Unchecked {
                            service: one.part,
                            adapter: one.adapter,
                            why,
                        })
                    }));
                first.claimed.extend(
                    asked
                        .into_iter()
                        .map(|one| one.wiring)
                        .filter(|wiring| wiring.state != crate::seed::State::AlreadyWired),
                );
                unclaimed
            }
            Err(why) => {
                let why = format!("who holds it could not be asked: {why}");
                first.unasked = first.unasked.take().or(ctx.dry_run.then_some(why.clone()));
                unknown(started, &why)
            }
        };
    if ctx.dry_run {
        return Vec::new();
    }
    stop_again(ctx, first, unclaimed).await
}

/// Each proof owed `left` asked, and what it came to recorded in `first`.
async fn proved(ctx: &Ctx, first: &mut FirstStart, left: &[String]) {
    let owing = crate::app::plugins::owing::asked(ctx, left).await;
    first.proved = owing.proved;
    first.stopped.extend(owing.stopped);
    first.unstopped.extend(owing.unstopped);
    first.unasked = owing.unasked;
}

/// Each part `unclaimed` names stopped again with what started with it, and recorded in
/// `first` as unclaimed, or, with each service declared `with` it, as still running and
/// why where the engine did not stop it:
/// every service the stop reached. Where the record of who holds each part could not be read,
/// each says so and names it. Where the project cannot be written to stop them, as
/// where what is installed cannot be read, each is stopped by its container alone.
async fn stop_again(
    ctx: &Ctx,
    first: &mut FirstStart,
    mut unclaimed: Vec<Unclaimed>,
) -> Vec<String> {
    let mut reached = Vec::new();
    if let Some(unread) = owning::unread_record(ctx) {
        for one in &mut unclaimed {
            one.why = format!("{}; {unread}", one.why);
        }
    }
    if !unclaimed.is_empty() && !ctx.dry_run {
        let parts: Vec<String> = unclaimed.iter().map(|one| one.service.clone()).collect();
        match stopped(ctx, &parts).await {
            Ok(addressed) => reached = addressed,
            Err(why) => {
                match halted_alone(ctx, &parts).await {
                    Ok(alone) => reached = alone,
                    Err(also) => {
                        first
                            .unstopped
                            .extend(accompanying(ctx, &parts).into_iter().map(|service| {
                                Unstopped {
                                    service: service.clone(),
                                    because: format!(
                                "nothing it trusts holds it, and {why}; stopping its container \
                                 alone failed too: {also}"
                            ),
                                }
                            }));
                    }
                }
            }
        }
    }
    first.unclaimed.extend(unclaimed);
    reached
}

/// `parts`, and each service of what is installed declared `with` one of them; `parts`
/// alone where what is installed cannot be read.
fn accompanying(ctx: &Ctx, parts: &[String]) -> Vec<String> {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    super::accompanied::besides(parts, false, &installed, &|_| false)
}

/// `parts`, and each service of what is installed declared `with` one of them, stopped by
/// the engine's id of each one's container, without the project lemonfiber writes; each
/// of them, said stopped, whether or not the engine still held it running.
///
/// # Errors
///
/// Why not, where the engine cannot say what runs, or would not stop them.
async fn halted_alone(ctx: &Ctx, parts: &[String]) -> Result<Vec<String>, String> {
    let alone = accompanying(ctx, parts);
    stopped_alone(ctx, &alone).await?;
    Ok(alone)
}

/// `alone` stopped by the engine's id of each one's container, without the project lemonfiber
/// writes, where the engine holds one of them running.
///
/// # Errors
///
/// Why not, where the engine cannot say what runs, or would not stop them.
pub(crate) async fn stopped_alone(ctx: &Ctx, alone: &[String]) -> Result<(), String> {
    let ids = Containers::listed(ctx).await?.live_ids(alone);
    if ids.is_empty() {
        return Ok(());
    }
    let mut command = ctx.settings.docker.command();
    command.push("stop".to_owned());
    command.extend(ids);
    let answered = stopping(ctx, &command).await;
    super::halted::after(ctx, &Action::Stop(alone.to_vec()), alone).await;
    answered
}

/// Nothing where `command` ran and stopped what it names, or why not.
async fn stopping(ctx: &Ctx, command: &[String]) -> Result<(), String> {
    match ctx.seams.runner.run(command).await {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(format!(
            "the container engine would not stop it: {}",
            refused.stderr.trim()
        )),
        Err(why) => Err(why.to_string()),
    }
}

/// What `ran`, the run of a start or a restart, came to; where it could not be run to the
/// end, its refusal, saying too what the first start of what it `addressed` came to,
/// `before` holding what the engine held before it, since an earlier try of it may have
/// started some of them; where `judging` is nothing, as of a run that starts nothing, its
/// refusal alone.
///
/// # Errors
///
/// Where the run could not be run to the end: its refusal, or the first start's where
/// that left a part unclaimed.
pub(crate) async fn ran_or_judged(
    ctx: &Ctx,
    ran: Result<crate::ports::process::Output, super::registry::Unrun>,
    judging: Option<(&Containers, &[String])>,
) -> Result<crate::ports::process::Output, Box<Problem>> {
    let unrun = match ran {
        Ok(output) => return Ok(output),
        Err(unrun) => unrun,
    };
    let problem = Box::new(unrun.problem());
    let Some((before, addressed)) = judging else {
        return Err(problem);
    };
    let first = started(ctx, before, addressed).await;
    Err(carried(problem, &first))
}

/// Why `part`, held by neither lemonfiber nor somebody else, as `because` says, was stopped
/// again with each service started with it, and that the stop failed where it did; and
/// each service that stop left running, with why.
pub(crate) async fn stopped_open(ctx: &Ctx, part: &str, because: &str) -> (String, Vec<Unstopped>) {
    let held = withheld::held(ctx);
    let because = withheld::text(held.as_deref(), because);
    let why = format!("nothing says lemonfiber or somebody else holds {part}: {because}");
    let mut first = FirstStart::default();
    stop_again(ctx, &mut first, unknown(&[part.to_owned()], &why)).await;
    let left: Vec<Unstopped> = first
        .unstopped
        .into_iter()
        .map(|one| Unstopped {
            because: withheld::text(held.as_deref(), &one.because),
            ..one
        })
        .collect();
    let failed = left
        .iter()
        .map(|one| format!(", which failed: {}", one.because))
        .collect::<Vec<_>>()
        .concat();
    let next = if owning::to_ask(ctx, part) {
        "; it was held before, so the next start of a form that holds it asks again".to_owned()
    } else {
        owning::unread_record(ctx).map_or_else(String::new, |unread| format!("; {unread}"))
    };
    (
        format!("{why}, so lemonfiber stops it again{failed}{next}"),
        left,
    )
}

/// `parts` stopped, with each service declared `with` one of them: every service the stop
/// addressed, or why the engine did not stop them.
async fn stopped(ctx: &Ctx, parts: &[String]) -> Result<Vec<String>, String> {
    let action = Action::Stop(parts.to_vec());
    let invocation = super::invocation(ctx, &[], &action)
        .await
        .map_err(|problem| problem.summary)?;
    let said = stopping(ctx, &invocation.command)
        .await
        .map(|()| invocation.addressed.clone());
    super::halted::after(ctx, &action, &invocation.addressed).await;
    said
}

#[cfg(test)]
mod tests;
