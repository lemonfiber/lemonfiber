//! Starting what an install placed, asking it what the manifest said it would answer,
//! and taking it back off the machine where it did not.
//!
//! **The proofs are the install's condition rather than a report on it.** A plugin
//! declares what must hold for it to be worth installing at all, and until now nothing
//! asked: `plugin claims` ran them against the recordings the author shipped, which is
//! what an author and a catalogue can do and is not a fact about anybody's machine.
//! This asks the service, on the machine it was just installed on, which is the only
//! place the question has an answer.
//!
//! **Asked by the evaluator everything else is asked by.** A live answer is read into
//! the shape a recorded one is read into, and [`crate::plugin::judging::judge`] decides
//! both — so a proof means the same thing whoever answered it, and a plugin cannot pass
//! against a recording under one rule and against its own service under another.
//!
//! **Nothing here is a second reversal.** The files an install wrote are put back by
//! the rollback layer, over the journal entries it already made. What this adds is the
//! one thing no journal entry describes: a container is not a file, nothing on disk
//! records that it is running, and a document removed out from under a running
//! container leaves something Compose will never be asked about again. So the container
//! comes off first and the rest is somebody else's machinery.

mod asking;
mod declaring;
mod healthy;
mod inside;
mod restarting;
mod waiting;

pub(super) use asking::answering;
pub(super) use healthy::passed;

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_plugin::Manifest;

use crate::error::{Problem, Remedy, State};
use crate::instant::Instant;
use crate::plugin::{Evidence, Installed, Proving, Verdict};
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};
pub(in crate::app::plugins) use restarting::Restarted;
pub(crate) use waiting::waiting;

use super::super::putting_back::Reversal;
use super::super::Ctx;
use super::UNPROVED;

/// How often a service that has not answered yet is asked again.
///
/// The same interval the start's own wait polls the engine on, because it is the same
/// question wearing a different coat: a container Compose has created is not yet a
/// service that answers, and what an operator is waiting for is the second one.
const POLL: Duration = Duration::from_millis(500);

/// Start the plugin's own services but each of `held`, held back until the operator gives
/// what it needs, and nothing else of the stack.
///
/// A plan of its own rather than a form's: what has to come up is the profile this
/// plugin's services were written into, the profile of any service they run inside, and
/// the services themselves, and starting a form would start whatever else that form
/// carries. The project already declares them: it is written before the register is,
/// which happens last, once the proofs have held.
///
/// # Errors
///
/// Where the engine could not be run, or ran and refused — and in either case the
/// install is put back first, so what the refusal says about the machine is what the
/// reversal left rather than what it was hoped to leave.
pub(crate) async fn started(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    (stamp, displaced): (Instant, &[String]),
    held: &[String],
) -> Result<(), Box<Problem>> {
    let services: Vec<String> = installed
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .filter(|service| !held.contains(service))
        .collect();
    if services.is_empty() {
        return Ok(());
    }
    let start = Action::Start(services.clone());
    let command = invocation(ctx, installed, stack, &start);
    let answered = match readied(ctx, (installed, stack), (&start, &services), displaced).await {
        Ok(()) => match pulled(ctx, &command).await {
            Ok(output) if output.succeeded() => return Ok(()),
            Ok(refused) => Ok(refused),
            Err(why) => Err(why.problem()),
        },
        Err(refused) => Err(*refused),
    };
    // Put back before the sentence about it is written. A failure here is the same
    // failure a proof that did not hold is — the install got no further — so it goes
    // back the same way, through the one reversal rather than a second of its own.
    let back = super::reversing(ctx, installed, stack, stamp).await;
    let problem = unstarted(&installed.plugin, &back);
    Err(Box::new(match answered {
        Ok(refused) => problem.with_detail(refused.stderr.trim().to_owned()),
        // The engine's own account underneath the install's, rather than in place of
        // it: what an operator has to act on is that nothing is installed, and *docker
        // is not on this machine* is why rather than what.
        Err(cause) => problem.caused_by(cause),
    }))
}

/// Bring the plugin's containers but each of `held` up, answering with why not where they
/// did not come.
///
/// For an update rather than an install. [`started`] puts the install back when the
/// engine refuses, which is right for an install and wrong for an update: what an
/// update starts is either the new version — whose reversal the update carries out
/// itself, beside putting the old one back — or the old version being put back, where
/// the only thing worse than it not starting is a reversal that took its files away
/// again for not starting.
pub(crate) async fn up(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    held: &[String],
) -> Option<String> {
    let services: Vec<String> = installed
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .filter(|service| !held.contains(service))
        .collect();
    if services.is_empty() {
        return None;
    }
    let start = Action::Start(services.clone());
    if let Err(refused) = readied(ctx, (installed, stack), (&start, &services), &[]).await {
        return Some(refused.summary);
    }
    match pulled(ctx, &invocation(ctx, installed, stack, &start)).await {
        Ok(output) if output.succeeded() => None,
        Ok(refused) => Some(format!(
            "the container engine refused to start it: {}",
            refused.stderr.trim()
        )),
        Err(why) => Some(why.to_string()),
    }
}

/// What starting the plugin's services with `command` came to, run again while a registry
/// refuses an image for its rate limit.
///
/// # Errors
///
/// Where the program could not be run, or the registry still refused after every try.
async fn pulled(
    ctx: &Ctx,
    command: &[String],
) -> Result<crate::ports::process::Output, crate::app::engine::registry::Unrun> {
    crate::app::engine::registry::ran(ctx.narrator.as_ref(), &|| ctx.seams.runner.run(command))
        .await
}

/// Let go of what `start` of `installed`'s `services` addresses, bring every container of
/// the project onto its service's networks, and take away first each one the start creates
/// again, those of `displaced` among them.
///
/// # Errors
///
/// Where what the start addresses could not be let go of, or a container it creates again
/// could not be taken away.
async fn readied(
    ctx: &Ctx,
    (installed, stack): (&Installed, &Path),
    (start, services): (&Action, &[String]),
    displaced: &[String],
) -> Result<(), Box<Problem>> {
    crate::app::engine::before(ctx, start, services)?;
    crate::app::project::renewed(ctx, services, displaced, |gone| {
        invocation(ctx, installed, stack, &Action::Remove(gone))
    })
    .await
}

/// Take the plugin's containers back off the machine.
///
/// Answers whether it could, rather than failing: this runs inside an install that is
/// already being put back, and a reversal that stopped at its first difficulty would
/// leave more behind than one that carried on and said what it could not do.
pub(crate) async fn removed(ctx: &Ctx, installed: &Installed, stack: &Path) -> bool {
    let services: Vec<String> = installed
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .collect();
    let command = invocation(ctx, installed, stack, &Action::Remove(services));
    matches!(ctx.seams.runner.run(&command).await, Ok(output) if output.succeeded())
}

/// The Compose invocation for this plugin's own services.
///
/// One builder for the starting and the taking back, because the two differ in the
/// verb and in nothing else — and an invocation built twice is an invocation that can
/// name a different project on the way out than it did on the way in.
pub(super) fn invocation(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    action: &Action,
) -> Vec<String> {
    let plan = Plan {
        forms: Vec::new(),
        profiles: std::iter::once(crate::plugin::profile_of(installed))
            .chain(super::super::project::hosting_with(ctx, installed))
            .collect(),
        services: installed
            .services
            .iter()
            .map(|placed| placed.service.clone())
            .collect(),
        dropped: Vec::new(),
        filtered: Vec::new(),
        footprint: crate::stack::closure::Footprint::default(),
        running: crate::stack::closure::Running::Unasked,
        vanished: Vec::new(),
        installing: Vec::new(),
        offer: None,
    };
    build(&plan, &ctx.settings, stack, action, ctx.environment)
}

/// What a rehearsal of installing `installed` says of asking the egress guard among its
/// services to hold its control credential; nothing on a run that acts.
pub(crate) fn rehearsed(ctx: &Ctx, installed: &Installed, acting: bool) -> Option<String> {
    (!acting)
        .then(|| crate::seed::run::would_restart(ctx, installed))
        .flatten()
}

/// Ask every proof of the service it names, now that there is one to ask, once an egress
/// guard among its services is asked to hold its control credential: what that came to,
/// where it was more than held at once. Each adapter is asked first, and performs its
/// upstream's first run, so a proof meets the service its recording was taken from.
///
/// The stated list and the manifest's own proofs are one list read twice — the first
/// is built one entry per declared proof, in the manifest's order — so they walk
/// together rather than being matched up by a name either could be missing.
///
/// One budget for the whole phase rather than one per proof. What an operator is
/// waiting out is a service that has not come up, and a plugin with five proofs
/// against a service that never answers must not wait five times as long as one with
/// a single proof.
pub(crate) async fn asked(
    ctx: &Ctx,
    manifest: &Manifest,
    (installed, held): (&Installed, &[String]),
    stack: &Path,
    source: &Path,
    stated: &mut [Proving],
) -> Option<String> {
    let deadline = ctx.seams.clock.now() + ctx.patience;
    let unheld = Installed {
        services: installed
            .services
            .iter()
            .filter(|placed| !held.contains(&placed.service))
            .cloned()
            .collect(),
        ..installed.clone()
    };
    let secured = crate::seed::run::securing_installed(ctx, &unheld, deadline)
        .await
        .as_ref()
        .map(crate::seed::run::Secured::said);
    let _ = crate::seed::run::guarding_installed(ctx, &unheld, deadline).await;
    // Where each of this plugin's services answers, read through the one answer every
    // caller that asks a plugin's service reads: a second way of composing an address
    // is a second port to be wrong about.
    let speaking = installed
        .services
        .iter()
        .filter(|placed| !placed.speaks.is_empty());
    for (placed, stated) in speaking.zip(stated.iter_mut().skip(manifest.proofs.len())) {
        if !held.contains(&placed.service) {
            stated.came_to = Some(spoken(ctx, stack, installed, placed, deadline).await);
        }
    }
    let reached = crate::plugin::answering(
        std::slice::from_ref(installed),
        crate::settings::names_a_domain(ctx),
    );
    let asking = manifest
        .proofs
        .iter()
        .zip(stated.iter_mut())
        .filter(|(_, stated)| !owing(stated, held));
    for (proof, stated) in asking {
        let placed = stated
            .of
            .as_deref()
            .and_then(|named| installed.services.iter().find(|one| one.service == named));
        let at = stated.of.as_deref().and_then(|named| reached.get(named));
        stated.came_to = Some(match (&proof.request, &proof.run, placed, at) {
            (None, Some(run), Some(placed), _) => {
                running(ctx, placed, run, &proof.expect, source).await
            }
            (Some(request), None, placed, Some(address)) => {
                healthy::passed(ctx, placed, address, deadline).await;
                answering(ctx, request, &proof.expect, address, deadline).await
            }
            (Some(request), None, Some(placed), None) => {
                asked_inside(ctx, placed, (request, &proof.expect), deadline).await
            }
            _ => Verdict::Unproven {
                why: "it does not settle one service and one asking, a request or a run, so \
                      nothing was asked"
                    .to_owned(),
            },
        });
    }
    secured
}

/// What asking `placed` `request` from inside its own network came to, held to `expect`.
pub(super) async fn asked_inside(
    ctx: &Ctx,
    placed: &crate::plugin::Placed,
    (request, expect): (&lemonfiber_plugin::Request, &lemonfiber_plugin::Expect),
    deadline: std::time::SystemTime,
) -> Verdict {
    let asked = inside::Asked {
        request,
        expect,
        image: lemonfiber_bundled::FENCE,
    };
    inside::answering(ctx, placed, &asked, deadline).await
}

/// What asking an adapter what it speaks came to: whether it speaks exactly the
/// contracts its manifest declares, asked again while it has not answered yet.
pub(super) async fn spoken(
    ctx: &Ctx,
    stack: &Path,
    installed: &Installed,
    placed: &crate::plugin::Placed,
    deadline: std::time::SystemTime,
) -> Verdict {
    loop {
        let reached = crate::plugin::reaching::reached(ctx, stack, placed).await;
        let asked = match &reached {
            Ok(adapter) => adapter.about().await.map_err(|failure| failure.to_string()),
            Err(why) => Err(why.clone()),
        };
        match (reached, asked) {
            (Ok(adapter), Ok(about)) => {
                return held_to(
                    ctx,
                    (stack, deadline),
                    &adapter,
                    (installed, placed),
                    &about,
                )
                .await
            }
            (Err(why), _) if ctx.seams.clock.now() >= deadline => {
                return Verdict::Unproven {
                    why: format!(
                        "{why}{}",
                        crate::app::engine::standing(ctx, &placed.service).await
                    ),
                }
            }
            (_, Err(why)) if ctx.seams.clock.now() >= deadline => return Verdict::Unproven { why },
            _ => tokio::time::sleep(POLL).await,
        }
    }
}

/// Every way an adapter's account of itself and its live cases depart from what its
/// plugin declares: the contracts it speaks, a release at the digest the upstream it
/// fronts is pinned by and none at any other, since that digest is the one its recordings
/// were taken from, and each live case of each contract answered as the contract says.
///
/// A service that speaks for itself is its own upstream, and an image cannot name its own
/// digest, so it may list no release; one it does list is held to its own pin. Where the
/// upstream is built on another's image, the release listed at its pin is the release it
/// was built from.
async fn held_to(
    ctx: &Ctx,
    (stack, deadline): (&Path, std::time::SystemTime),
    adapter: &lemonfiber_contract::Contracted,
    (installed, placed): (&Installed, &crate::plugin::Placed),
    about: &lemonfiber_contract::adapter::About,
) -> Verdict {
    let mut faults = Vec::new();
    let declared: BTreeSet<&str> = placed.speaks.iter().map(String::as_str).collect();
    let said: BTreeSet<&str> = about.speaks.iter().map(String::as_str).collect();
    if said != declared {
        faults.push(format!(
            "it says it speaks {said:?}, and its manifest says {declared:?}"
        ));
    }
    let upstream = installed.upstream_of(placed);
    if let Some(upstream) = upstream.filter(|upstream| {
        placed.fronts.is_some()
            && !about
                .releases
                .iter()
                .any(|release| release.digest == upstream.digest)
    }) {
        faults.push(format!(
            "it lists no release recorded at {}, the digest {} is pinned by",
            upstream.digest, upstream.service
        ));
    }
    faults.extend(about.releases.iter().filter_map(|release| {
        let pinned = upstream.filter(|pinned| pinned.digest != release.digest)?;
        Some(format!(
            "it lists release {} at {}, and its recordings were taken from {} alone",
            release.version, release.digest, pinned.digest
        ))
    }));
    faults.extend(upstream.and_then(|upstream| {
        let built_on = upstream.built_on.as_ref()?;
        about
            .releases
            .iter()
            .find(|release| {
                release.digest == upstream.digest && release.version != built_on.release
            })
            .map(|release| {
                format!(
                    "it lists release {} at {}, and {} is built on {} {}",
                    release.version,
                    release.digest,
                    upstream.service,
                    built_on.image,
                    built_on.release
                )
            })
    }));
    let spoken: Vec<_> = lemonfiber_contract::capabilities::all()
        .into_iter()
        .filter(|one| placed.answers(one.name, one.major))
        .collect();
    for capability in &spoken {
        for case in lemonfiber_contract::conformance::live(capability) {
            let statuses = case.expect.statuses();
            match adapter.unkeyed(case.operation).await {
                Ok(status) if statuses.contains(&status) => {}
                Ok(status) => faults.push(format!(
                    "{} answered {status}, and the contract refuses it with {statuses:?}",
                    case.case
                )),
                Err(failure) => faults.push(format!("{}: {failure}", case.case)),
            }
        }
    }
    faults.extend(declaring::undeclarable(adapter, placed).await);
    if !faults.is_empty() {
        return Verdict::Failed { faults };
    }
    let restarted = Restarted {
        ctx,
        stack,
        installed,
        placed,
        adapter,
    };
    claiming(ctx, (adapter, deadline), (installed, placed), &restarted).await
}

/// What claiming the part an adapter speaking `owner.claim` stands in front of came to:
/// passed where it is lemonfiber's once claimed with the credential its plugin minted or
/// the code the operator entered, or the adapter speaks no such contract; open where it
/// takes a code nobody entered; failed otherwise.
async fn claiming(
    ctx: &Ctx,
    (adapter, deadline): (&lemonfiber_contract::Contracted, std::time::SystemTime),
    (installed, placed): (&Installed, &crate::plugin::Placed),
    restarts: &dyn crate::seed::run::owning::Restarts,
) -> Verdict {
    use crate::seed::run::owning::{claimed_as_installed, unclaimed, Installing};
    if !placed.answers(claim::CAPABILITY, claim::MAJOR) {
        return Verdict::Passed;
    }
    let spoken = lemonfiber_contract::spoken(claim::CAPABILITY, claim::MAJOR);
    healthy::upstream_answering(ctx, adapter, deadline).await;
    let part = claim::Adapter(adapter.clone());
    let reaching = crate::seed::run::owning::Reaching {
        part: &part,
        restarts,
    };
    let fault = match claimed_as_installed(ctx, installed, placed, reaching).await {
        Installing::Unentered(why) => return Verdict::Open { why },
        Installing::Answered(Ok(owner)) => unclaimed(
            placed.called(),
            owner,
            &placed.upstream_settings(&installed.plugin),
        ),
        Installing::Answered(Err(failure)) => Some(format!("{spoken}: claim: {failure}")),
    };
    fault.map_or(Verdict::Passed, |fault| Verdict::Failed {
        faults: vec![fault],
    })
}

/// What running the image's own program for one proof came to, with a throwaway copy of
/// the starting files the plugin's source at `source` ships for the service.
pub(super) async fn running(
    ctx: &Ctx,
    placed: &crate::plugin::Placed,
    run: &lemonfiber_plugin::Run,
    expect: &lemonfiber_plugin::Expect,
    source: &Path,
) -> Verdict {
    let starting = crate::plugin::program::Starting {
        root: source,
        service: &placed.service,
    };
    let came = crate::plugin::program::performed(
        ctx.seams.program.as_ref(),
        placed,
        crate::plugin::program::Asking {
            run,
            operator: &crate::plugin::program::Operator::of(ctx),
            starting: Some(starting),
            confined: ctx.seams.confined.as_ref(),
        },
        ctx.seams.random.as_ref(),
    )
    .await;
    crate::plugin::program::verdict(&came, expect)
}

/// Whether every proof held.
///
/// **Unproven does not pass here, and that is where this parts company with the
/// author's own read.** Against the recordings a plugin ships, unproven means the
/// evidence is missing and the author is the one who can add it, so it leaves the
/// plugin installable. Against the service, unproven means the service did not answer
/// the thing the plugin said it would — which is exactly what the proof exists to
/// establish, and installing over it would be reporting an install as complete on the
/// strength of a question nobody got an answer to.
///
/// Reported as unproven either way. What it is called and what it costs are two
/// decisions, and a verdict renamed to justify the cost would tell an operator their
/// service is broken when what happened is that nothing answered.
pub(crate) fn held(proofs: &[Proving]) -> bool {
    proofs
        .iter()
        .all(|one| matches!(one.came_to, Some(Verdict::Passed | Verdict::Open { .. })))
}

/// Each of `installed`'s services `waiting` holds back until the operator gives what it
/// needs.
pub(crate) fn held_back(waiting: &[crate::model::Waiting], installed: &Installed) -> Vec<String> {
    waiting
        .iter()
        .map(|one| one.service.clone())
        .filter(|service| {
            installed
                .services
                .iter()
                .any(|placed| &placed.service == service)
        })
        .collect()
}

/// Whether every one of `proofs` but those `owed` held, as [`held`] says.
pub(crate) fn held_but_owed(proofs: &[Proving], owed: &[String]) -> bool {
    let asked: Vec<Proving> = proofs
        .iter()
        .filter(|one| !owed.contains(&one.proof))
        .cloned()
        .collect();
    held(&asked)
}

/// Each of `proofs` asked of one of `held`, held back until the operator gives what it
/// needs, by its id: owed until the act that gives the last of that starts it.
pub(crate) fn owed(proofs: &[Proving], held: &[String]) -> Vec<String> {
    proofs
        .iter()
        .filter(|one| owing(one, held))
        .map(|one| one.proof.clone())
        .collect()
}

/// Whether `proof` is asked of one of `held`.
fn owing(proof: &Proving, held: &[String]) -> bool {
    proof.of.as_ref().is_some_and(|of| held.contains(of))
}

/// What the verdicts on this run were reached against.
///
/// `Service` and never `Recordings`, because nothing here reads a recording. It is a
/// field rather than a sentence for the reason the weaker value is one: a consumer
/// handed a verdict has nothing else in the document to tell a recording that answered
/// from a service that did.
pub(crate) const AGAINST: Evidence = Evidence::Service;

/// The plugin's own container would not start.
fn unstarted(plugin: &str, back: &Reversal) -> Problem {
    Problem::new(
        UNPROVED,
        format!("{plugin}'s service would not start, so nothing about it could be proved"),
        super::left_behind(back),
        Remedy::new("Check that the stack is set up and the container engine is running"),
    )
    .in_state(State::Guided)
}
