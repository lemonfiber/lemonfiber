//! The proofs an install or an update owed a service it held back, asked by the act that
//! gives the last of what that service waits for and starts it.

use std::path::Path;

use crate::plugin::{Installed, Proving, Verdict};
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
/// held as owed no longer. Where one did not hold, every service of its plugin among
/// `started` is stopped again and its proofs stay owed; where one cannot be stopped, it is
/// said with why, and so is why none could be asked where they could not.
pub(crate) async fn asked(ctx: &Ctx, started: &[String]) -> Owing {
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
    let mut kept = false;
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
        let _ = crate::seed::run::securing_installed(ctx, &one, deadline).await;
        let mut proved = Vec::new();
        for proof in due {
            proved.push(Proving {
                came_to: Some(came_to(ctx, &stack, &one, &proof, deadline).await),
                ..proof
            });
        }
        if proving::held(&proved) {
            let paid: Vec<&str> = proved.iter().map(|one| one.proof.as_str()).collect();
            register.owing(&one.plugin, |owed| {
                owed.retain(|id| !paid.contains(&id.as_str()));
            });
            kept = true;
        } else {
            match stopped(ctx, &one, &stack, &ours).await {
                Ok(()) => owing.stopped.extend(ours),
                Err(because) => owing.unstopped.extend(ours.into_iter().map(|service| {
                    crate::model::Unstopped {
                        service,
                        because: because.clone(),
                    }
                })),
            }
        }
        owing.proved.extend(proved);
    }
    if kept {
        owing.unasked = paid(ctx, &register).err();
    }
    owing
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
    super::writing::stack_manifest(ctx)
        .and_then(|manifest| {
            super::super::project::rewritten(
                ctx,
                &manifest,
                register.installed(),
                crate::settings::OPERATION,
                ctx.stamp(),
            )
        })
        .map_err(|problem| unkept("the project", problem))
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

/// Each proof `one` owes one of `started`, not yet asked.
fn due(one: &Installed, started: &[String]) -> Vec<Proving> {
    one.owed_proofs()
        .into_iter()
        .filter(|proof| proof.of.as_ref().is_some_and(|of| started.contains(of)))
        .collect()
}

/// What asking `proof`, one of `one`'s, came to.
async fn came_to(
    ctx: &Ctx,
    stack: &Path,
    one: &Installed,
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
        return proving::spoken(ctx, stack, one, placed, deadline).await;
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
