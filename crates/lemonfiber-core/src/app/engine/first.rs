//! The first start of a service the stack held back until the operator gave what it waits
//! for, or of one owed a proof: whatever starts it, it is claimed as soon as it answers,
//! stopped again where it cannot be, and asked the proofs it owes.
//!
//! A part held back is not running when install's first run claims, so the start that
//! first runs it is the first that can. A part nobody claimed answers whoever on the
//! network registers first, so no start leaves one running.

use std::collections::BTreeSet;

use super::recreated::Containers;
use crate::app::Ctx;
use crate::error::codes::life::{UNCLAIMED_RUNNING, UNCLAIMED_STOPPED};
use crate::error::{Problem, Remedy};
use crate::model::{FirstStart, Unclaimed, Unstopped};
use crate::stack::compose::Action;
use lemonfiber_manifest::Manifest;

mod ready;
pub(crate) mod withheld;

/// What first starting each service held back or owed a proof that runs now came to,
/// where its container runs, is paused or is restarting now and the start reached it: the
/// start `addressed` it, `before` held no container of it, or, where `before` could not
/// say or held it paused or restarting, its adapter does not answer that its part is held.
/// Each part, with the adapter in front of it, is waited on within install's patience
/// until it answers its health and the adapter says its upstream answers, and claimed as
/// soon as it does, whatever else is still starting; one whose wait runs out is not asked
/// and is stopped again at once. Each part that could not be claimed is stopped again with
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
    let (first, halted) = judged(ctx, before, addressed).await;
    let held = withheld::held(ctx);
    (withheld::first_start(held.as_deref(), first), halted)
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
            let (started, unasked) = reached(ctx, before, addressed, candidates).await;
            let (mut first, mut halted) =
                ready::claimed_as_ready(ctx, &manifest, &started, &now).await;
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
            let (started, unasked) = reached(ctx, before, addressed, candidates).await;
            let mut first = ran(ctx, &started).await;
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
/// the engine held before it: each it addressed, and each with no container before it;
/// none that was running; and, where the engine could not say what it held or one was
/// paused or restarting, each but those whose adapter answers that lemonfiber or somebody
/// else holds its part, the claim then judging each as it judges every other. Each of
/// `claimable` the start reached is judged as those last are, whatever started it and
/// whatever the record says of it: each part claimed over `owner.claim`, or, where what is
/// claimed could not be read, each service the start addressed that was not running
/// before it. Beside them,
/// each of those judged so left unclaimed, where what is installed could not be read to
/// ask.
async fn reached(
    ctx: &Ctx,
    before: &Containers,
    addressed: &[String],
    (firsts, claimable): (Vec<String>, Vec<String>),
) -> (Vec<String>, Vec<Unclaimed>) {
    let reaching = |one: &String| addressed.contains(one) || before.unread() || !before.ran(one);
    let sure = |one: &String| addressed.contains(one) || !(before.unread() || before.live(one));
    let (sure, mut unsure): (Vec<String>, Vec<String>) =
        firsts.into_iter().filter(reaching).partition(sure);
    let judged: Vec<String> = claimable
        .into_iter()
        .filter(|one| reaching(one) && !sure.contains(one) && !unsure.contains(one))
        .collect();
    unsure.extend(judged);
    match crate::seed::run::owning::held_among(ctx, &unsure).await {
        Ok(held) => (
            sure.into_iter()
                .chain(unsure.into_iter().filter(|one| !held.contains(one)))
                .collect(),
            Vec::new(),
        ),
        Err(why) => (
            sure,
            unknown(&unsure, &format!("who holds it could not be asked: {why}")),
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
            ran(ctx, &started).await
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

/// Each service `addressed` that `before` did not hold running.
fn unread(before: &Containers, addressed: &[String]) -> BTreeSet<String> {
    addressed
        .iter()
        .filter(|service| !before.ran(service))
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
async fn ran(ctx: &Ctx, started: &[String]) -> FirstStart {
    let mut first = FirstStart::default();
    if started.is_empty() {
        return first;
    }
    let stopped = claimed(ctx, &mut first, started, None).await;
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
/// not come up, recorded in `first`, and each part not claimed stopped again with what
/// started with it: every service the stop reached. A rehearsal stops nothing.
async fn claimed(
    ctx: &Ctx,
    first: &mut FirstStart,
    started: &[String],
    unready: Option<&str>,
) -> Vec<String> {
    let unclaimed: Vec<Unclaimed> =
        match crate::seed::run::owning::claimed_at_start(ctx, started, unready).await {
            Ok(asked) => {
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

/// Why `first` refuses, in one sentence, where it left a part unclaimed; nothing otherwise.
pub(crate) fn refusal(first: &FirstStart) -> Option<String> {
    refused(first).err().map(|refused| refused.summary)
}

/// Each part `unclaimed` names stopped again with what started with it, and recorded in
/// `first` as unclaimed, or as still running and why where the engine did not stop it:
/// every service the stop reached. Where the project cannot be written to stop them, as
/// where what is installed cannot be read, each is stopped by its container alone.
async fn stop_again(ctx: &Ctx, first: &mut FirstStart, unclaimed: Vec<Unclaimed>) -> Vec<String> {
    let mut reached = Vec::new();
    if !unclaimed.is_empty() && !ctx.dry_run {
        let parts: Vec<String> = unclaimed.iter().map(|one| one.service.clone()).collect();
        match stopped(ctx, &parts).await {
            Ok(addressed) => reached = addressed,
            Err(why) => match halted_alone(ctx, &parts).await {
                Ok(alone) => reached = alone,
                Err(also) => {
                    first
                        .unstopped
                        .extend(parts.iter().map(|service| Unstopped {
                            service: service.clone(),
                            because: format!(
                                "nothing it trusts holds it, and {why}; stopping its container \
                                 alone failed too: {also}"
                            ),
                        }));
                }
            },
        }
    }
    first.unclaimed.extend(unclaimed);
    reached
}

/// `parts`, and each service of what is installed declared `with` one of them, stopped by
/// the engine's id of each one's container, without the project lemonfiber writes; each
/// of them, said stopped, whether or not the engine still held it running.
///
/// # Errors
///
/// Why not, where the engine cannot say what runs, or would not stop them.
async fn halted_alone(ctx: &Ctx, parts: &[String]) -> Result<Vec<String>, String> {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let alone = super::accompanied::besides(parts, false, &installed, &|_| false);
    let ids = Containers::listed(ctx).await?.live_ids(&alone);
    if ids.is_empty() {
        return Ok(alone);
    }
    let mut command = vec!["docker".to_owned()];
    if let Some(endpoint) = ctx.settings.docker.endpoint() {
        command.extend(["--host".to_owned(), endpoint.to_owned()]);
    }
    command.push("stop".to_owned());
    command.extend(ids);
    let answered = stopping(ctx, &command).await;
    super::halted::after(ctx, &Action::Stop(alone.clone()), &alone).await;
    answered.map(|()| alone)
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

/// Nothing where `first` left no part it could not claim.
///
/// # Errors
///
/// [`UNCLAIMED_STOPPED`], naming each part it could not claim, the adapter asked to claim
/// it and why it could not; [`UNCLAIMED_RUNNING`] in its place where a stop of them failed
/// too, naming as well each still running and why it could not be stopped.
pub(crate) fn refused(first: &FirstStart) -> Result<(), Box<Problem>> {
    if first.unclaimed.is_empty() {
        return Ok(());
    }
    let running = |service: &str| first.unstopped.iter().any(|one| one.service == service);
    let (left, halted): (Vec<&str>, Vec<&str>) = first
        .unclaimed
        .iter()
        .map(|one| one.service.as_str())
        .partition(|service| running(service));
    let summary = [
        (!halted.is_empty()).then(|| {
            format!(
                "{} could not be claimed when it first started, so it was stopped again",
                halted.join(", ")
            )
        }),
        (!left.is_empty()).then(|| {
            format!(
                "{} could not be claimed when it first started, and is still running",
                left.join(", ")
            )
        }),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("; ");
    let problem = if first.unstopped.is_empty() {
        Problem::new(
            UNCLAIMED_STOPPED,
            summary,
            "A part nobody holds answers whoever on the network registers first, so lemonfiber \
             stops it again. Every value given was kept.",
            Remedy::new(
                "Put right what stopped the claim, then start a form that holds it: that start \
                 claims it again",
            ),
        )
    } else {
        Problem::new(
            UNCLAIMED_RUNNING,
            summary,
            "A part nobody holds answers whoever on the network registers first, and stopping \
             it again failed, so it is still running. Every value given was kept.",
            Remedy::new(
                "Stop what is still running yourself, put right what stopped the claim, then \
                 start a form that holds it: that start claims it again",
            ),
        )
    };
    Err(Box::new(problem.with_detail(said(first).join("; "))))
}

/// Each part `first` could not claim, the adapter asked to claim it and why it could not;
/// each service stopped again because a proof did not hold; each still running, with
/// why; and why the proofs could not be asked, where they could not.
fn said(first: &FirstStart) -> Vec<String> {
    first
        .unclaimed
        .iter()
        .map(|one| match &one.adapter {
            Some(adapter) => format!("{}, claimed through {adapter}: {}", one.service, one.why),
            None => format!("{}: {}", one.service, one.why),
        })
        .chain(first.stopped.iter().map(|service| {
            format!("{service} was stopped again, since a proof owed it did not hold")
        }))
        .chain(first.unstopped.iter().map(|one| {
            format!(
                "{} is still running, though it was to be stopped again: {}",
                one.service, one.because
            )
        }))
        .chain(
            first
                .unasked
                .iter()
                .map(|why| format!("the proofs owed what it started were not asked: {why}")),
        )
        .collect()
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

/// `problem`, a start's that ended before it settled, saying too what its first start came
/// to: each service stopped again, each still running and why the proofs were not asked,
/// where there is any. Where that first start left a part unclaimed, its refusal instead,
/// saying too how the start then ended.
pub(crate) fn carried(problem: Box<Problem>, first: &FirstStart) -> Box<Problem> {
    if let Err(refusal) = refused(first) {
        let ended = std::iter::once(format!(
            "the start then ended before it settled: {}",
            problem.summary
        ));
        let detail: Vec<String> = refusal.detail.clone().into_iter().chain(ended).collect();
        return Box::new((*refusal).with_detail(detail.join("; ")));
    }
    let mut detail: Vec<String> = problem.detail.clone().into_iter().collect();
    let first = said(first);
    if first.is_empty() {
        return problem;
    }
    detail.extend(first);
    Box::new((*problem).with_detail(detail.join("; ")))
}

/// Why `part`, held by neither lemonfiber nor somebody else, as `because` says, was stopped
/// again with each service started with it, and that the stop failed where it did; and
/// each service that stop left running, with why.
pub(crate) async fn stopped_open(ctx: &Ctx, part: &str, because: &str) -> (String, Vec<Unstopped>) {
    let held = withheld::held(ctx);
    let because = withheld::text(held.as_deref(), because);
    let why = format!("neither lemonfiber nor somebody else holds {part}: {because}");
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
    (format!("{why}, so lemonfiber stops it again{failed}"), left)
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
