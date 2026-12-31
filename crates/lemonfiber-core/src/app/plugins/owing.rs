//! The proofs an install or an update owed a service it held back, asked by the act that
//! gives the last of what that service waits for and starts it.

use std::collections::BTreeSet;
use std::path::Path;

use lemonfiber_contract::capabilities::network::egress;

use crate::plugin::{Installed, Mark, MarkedProof, Proving, Stands, Verdict};
use crate::stack::compose::Action;

use super::super::Ctx;
use super::{proving, reproving};

/// What asking the proofs owed the services an act started came to.
#[derive(Debug, Default)]
pub(crate) struct Owing {
    /// Each owed proof it asked, with what it came to.
    pub proved: Vec<Proving>,
    /// Each service stopped again because a proof owed it did not hold.
    pub stopped: Vec<String>,
    /// Each service a proof owed it did not hold for that could not be stopped again, with
    /// why.
    pub unstopped: Vec<crate::model::Unstopped>,
    /// Why the proofs owed the services it started could not be asked, or what they came to
    /// could not be kept, where it could not.
    pub unasked: Option<String>,
}

/// Ask every proof owed one of `started`, which an act just started, and record each that
/// held as owed no longer, clearing each mark whose proofs all did. Where one did not hold,
/// every service of its plugin among `started` is stopped again and its proofs stay owed;
/// where one cannot be stopped, it is said with why, and so is why none could be asked where
/// they could not. Each such service is marked in the record with the proofs that did not
/// hold, as stopped again or as left running and why.
pub(crate) async fn asked(ctx: &Ctx, started: &[String]) -> Owing {
    asking(ctx, started, proving::Upstream::MayRestart).await
}

/// [`asked`] of `running`, which run since they could not be stopped: nothing of them is started
/// again for it.
pub(super) async fn asked_as_they_run(ctx: &Ctx, running: &[String]) -> Owing {
    asking(ctx, running, proving::Upstream::StaysAsItRuns).await
}

/// [`asked`], `upstream` saying whether one of `started` may be started again for it.
async fn asking(ctx: &Ctx, started: &[String], upstream: proving::Upstream) -> Owing {
    let mut owing = Owing::default();
    if started.is_empty() {
        return owing;
    }
    let mut register = match super::read(ctx) {
        Ok(register) => register,
        Err(problem) => {
            owing.unasked = Some(format!(
                "the record of what is installed could not be read: {}",
                problem.summary
            ));
            return owing;
        }
    };
    let Some(stack) = super::super::project::directory(ctx) else {
        owing.unasked = Some("this machine has no stack directory to ask them in".to_owned());
        return owing;
    };
    let deadline = ctx.seams.clock.now() + ctx.patience;
    let unmanaged = crate::seed::run::unmanaged_here(ctx);
    let (mut kept, mut marked) = (false, false);
    for one in register.installed().to_vec() {
        let ours: Vec<String> = one
            .services
            .iter()
            .map(|placed| placed.service.clone())
            .filter(|service| started.contains(service))
            .collect();
        let due = due(&one, &ours);
        if due.is_empty() {
            continue;
        }
        let guard_left = one.services.iter().any(|placed| {
            placed.answers(egress::CAPABILITY, egress::MAJOR) && unmanaged.contains(&placed.service)
        });
        if !guard_left && upstream == proving::Upstream::MayRestart {
            let _ = crate::seed::run::securing_installed(ctx, &one, deadline).await;
        }
        let mut proved = Vec::new();
        for proof in due {
            let came_to =
                came_to(ctx, &stack, (&one, &unmanaged, upstream), &proof, deadline).await;
            let said = match &proof.of {
                Some(of) if proof.proof == crate::plugin::speaking(of).proof => {
                    proving::said(ctx, of, &came_to).await
                }
                _ => Vec::new(),
            };
            proved.push(Proving {
                came_to: Some(came_to),
                said,
                ..proof
            });
        }
        if proving::held(&proved) {
            let paid: Vec<&str> = proved.iter().map(|one| one.proof.as_str()).collect();
            register.changing(&one.plugin, |one| {
                one.owed.retain(|id| !paid.contains(&id.as_str()));
                one.unmark_paid();
            });
            kept = true;
        } else {
            let stands = match stopped(ctx, &one, &stack, &ours).await {
                Ok(()) => {
                    owing.stopped.extend(ours.iter().cloned());
                    Stands::Stopped
                }
                Err(because) => {
                    owing
                        .unstopped
                        .extend(ours.iter().map(|service| crate::model::Unstopped {
                            service: service.clone(),
                            because: because.clone(),
                        }));
                    Stands::Running {
                        because: Some(because),
                    }
                }
            };
            register.changing(&one.plugin, |one| one.mark(marks(&ours, &stands, &proved)));
            marked = true;
        }
        owing.proved.extend(proved);
    }
    if kept {
        owing.unasked = paid(ctx, &register).err();
    } else if marked {
        owing.unasked = held_back(ctx, &register).err();
    }
    owing
}

/// The mark each of `services` carries, left as `stands` by proofs `proved` asked of their
/// plugin: each of those that did not hold.
fn marks(services: &[String], stands: &Stands, proved: &[Proving]) -> Vec<Mark> {
    let proofs: Vec<MarkedProof> = proved
        .iter()
        .filter(|one| !proving::held(std::slice::from_ref(one)))
        .filter_map(MarkedProof::of)
        .collect();
    services
        .iter()
        .map(|service| Mark {
            plugin: None,
            service: service.clone(),
            stands: stands.clone(),
            proofs: Some(proofs.clone()),
        })
        .collect()
}

/// `register`, each proof that held owed no longer, kept, and the project it comes to
/// written, so a service no proof is owed any more is written under its own profile again;
/// why not, where either could not be.
fn paid(ctx: &Ctx, register: &crate::plugin::Register) -> Result<(), String> {
    let unkept = |what: &str, problem: Box<crate::error::Problem>| {
        format!(
            "the proofs held, and {what} could not be written: {}",
            problem.summary
        )
    };
    super::super::record::keep(super::kept_at(ctx).as_deref(), register)
        .map_err(|problem| unkept("the record of what is installed", problem))?;
    projected(ctx, register).map_err(|problem| unkept("the project", problem))
}

/// `register`, each service a proof did not hold for marked, kept, and the project it comes to
/// written, so each of them is held back there too; why not, where either could not be.
fn held_back(ctx: &Ctx, register: &crate::plugin::Register) -> Result<(), String> {
    let unkept = |place: &str, problem: Box<crate::error::Problem>| {
        format!(
            "what the proofs came to could not be kept in {place}: {}",
            problem.summary
        )
    };
    super::super::record::keep(super::kept_at(ctx).as_deref(), register)
        .map_err(|problem| unkept("the record of what is installed", problem))?;
    projected(ctx, register).map_err(|problem| unkept("the project", problem))
}

/// The project `register` comes to, written.
///
/// # Errors
///
/// Where the stack cannot be read or the project cannot be written.
fn projected(
    ctx: &Ctx,
    register: &crate::plugin::Register,
) -> Result<(), Box<crate::error::Problem>> {
    let manifest = super::writing::stack_manifest(ctx)?;
    super::super::project::rewritten(
        ctx,
        &manifest,
        register.installed(),
        crate::settings::OPERATION,
        ctx.stamp(),
    )
}

/// `services` of `one` stopped; why not, where the engine did not stop them.
async fn stopped(
    ctx: &Ctx,
    one: &Installed,
    stack: &Path,
    services: &[String],
) -> Result<(), String> {
    let stop = proving::invocation(
        ctx,
        &proving::Addressed::of(ctx, one),
        stack,
        &Action::Stop(services.to_vec()),
    );
    match ctx.seams.runner.run(&stop).await {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(format!(
            "the container engine would not stop it: {}",
            refused.stderr.trim()
        )),
        Err(why) => Err(why.to_string()),
    }
}

/// Each proof owed one of `started`, not yet asked: what a rehearsal of the start of them
/// names, asking none.
pub(crate) fn owed(ctx: &Ctx, started: &[String]) -> Vec<Proving> {
    super::read(ctx)
        .map(|register| {
            register
                .installed()
                .iter()
                .flat_map(|one| due(one, started))
                .collect()
        })
        .unwrap_or_default()
}

/// Each proof `one` owes one of `started`, not yet asked.
fn due(one: &Installed, started: &[String]) -> Vec<Proving> {
    one.owed_proofs()
        .into_iter()
        .filter(|proof| proof.of.as_ref().is_some_and(|of| started.contains(of)))
        .collect()
}

/// What asking `proof`, one of `one`'s, came to. A service of `unmanaged` is asked what it
/// speaks and claimed by nobody, since the operator keeps it.
async fn came_to(
    ctx: &Ctx,
    stack: &Path,
    (one, unmanaged, upstream): (&Installed, &BTreeSet<String>, proving::Upstream),
    proof: &Proving,
    deadline: std::time::SystemTime,
) -> Verdict {
    let Some(placed) = proof
        .of
        .as_deref()
        .and_then(|of| one.services.iter().find(|placed| placed.service == of))
    else {
        return unproven("its service is not in the record of what is installed");
    };
    if proof.proof == crate::plugin::speaking(&placed.service).proof {
        return if unmanaged.contains(&placed.service) {
            proving::conforming(ctx, stack, one, placed, deadline)
                .await
                .err()
                .unwrap_or(Verdict::Passed)
        } else {
            proving::spoken(ctx, stack, (one, upstream), placed, deadline).await
        };
    }
    if let Some(run) = one.run_proofs.iter().find(|run| run.proof == proof.proof) {
        return reproving::rerun(ctx, one, run).await;
    }
    let Some(request) = one
        .request_proofs
        .iter()
        .find(|request| request.proof == proof.proof)
    else {
        return unproven("it is not among the proofs the record of what is installed keeps");
    };
    let reached = crate::plugin::answering(
        std::slice::from_ref(one),
        crate::settings::names_a_domain(ctx),
    );
    let asked = (&request.request, &request.expect);
    match reached.get(&placed.service) {
        Some(address) => {
            proving::passed(ctx, Some(placed), address, deadline).await;
            proving::answering(ctx, asked.0, asked.1, address, deadline).await
        }
        None => proving::asked_inside(ctx, placed, asked, deadline).await,
    }
}

/// Unproven, for `why`.
fn unproven(why: &str) -> Verdict {
    Verdict::Unproven {
        why: why.to_owned(),
    }
}

#[cfg(test)]
mod tests;
