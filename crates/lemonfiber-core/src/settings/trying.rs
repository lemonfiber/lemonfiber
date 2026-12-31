//! What a secret the operator enters is proven by before it is kept, and proving it.
//!
//! What the egress guard in force signs in to its VPN with is proven by the tunnel it opens. The
//! guard's own image is started once beside the stack, in a container on no network of it, with
//! the settings it runs with and the value over standard input alone. The fence's program beside
//! it asks where the tunnel comes out, once every other way out is refused, or, where the operator
//! has lemonfiber ask no address service, whether the tunnel received anything. The container
//! keeps what the guard writes in memory, and goes when it ends.

use std::collections::BTreeMap;
use std::time::Duration;

use lemonfiber_contract::capabilities::network::egress;
use lemonfiber_manifest::container::within;
use lemonfiber_manifest::Manifest;

use crate::app::engine::registry::one_off;
use crate::app::{Ctx, Entered};
use crate::error::codes::cred::{GIVEN_REJECTED, GIVEN_UNANSWERED};
use crate::error::codes::setting::HALF_A_LOGIN;
use crate::error::{Code, Problem, Remedy, State};
use crate::fence::trying::{arguments, handed, read, CameTo, OPENS_WITHIN};
use crate::fence::{WAITING, WAITING_IN};
use crate::plugin::{Holding, Installed, Variable};
use crate::ports::program::{Bound, Ended, Joined, Run};
use crate::project::entry::{DROPPED, PROCESSES, SECURITY};
use crate::project::Alone;

use super::Resolved;

/// Each path beside its configuration a guard writes what it signs in with at, with the options
/// it is mounted under: where an init keeps the environment, and where `OpenVPN` reads a login.
const IN_MEMORY: [(&str, &str); 2] = [("/run", "exec"), ("/etc/openvpn", "")];

/// How long past the try itself its container is given to start and end.
const AROUND: Duration = Duration::from_secs(30);

/// The most of what the program writes that is read.
const READ_AT_MOST: usize = 4096;

/// What a secret is proven by before it is kept.
#[derive(Debug)]
pub(super) enum Proof {
    /// The tunnel the egress guard in force opens with it.
    Tunnel(Dialling),
}

/// The guard a login is tried in, and what it is started with.
#[derive(Debug)]
pub(super) struct Dialling {
    /// The guard's service.
    guard: String,
    /// What it is started with, its secrets apart.
    alone: Alone,
    /// Each secret it is handed.
    secrets: Vec<Variable>,
}

/// What `secret` is proven by where it can be tried before it is kept, `resolved` answering the
/// settings it is tried with; nothing where nothing tries it, and where the guard is handed it
/// only under settings that do not hold.
pub(super) fn proven_by(
    ctx: &Ctx,
    (manifest, installed): (&Manifest, &[Installed]),
    resolved: &Resolved,
    secret: &str,
) -> Option<Proof> {
    let project =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = crate::app::targets::host_fillers(ctx, manifest, project.as_deref());
    let (filler, _) = fillers.filling(egress::CAPABILITY)?;
    let guard = fillers.behind(filler).id.clone();
    let (_, _, secrets) = super::files::every_file(Some(manifest), installed, resolved)
        .into_iter()
        .find(|(service, _, _)| *service == guard)?;
    if !secrets.iter().any(|one| stored(one) == Some(secret)) {
        return None;
    }
    let alone =
        resolved.project(|reading| crate::project::alone(manifest, installed, &guard, reading))?;
    Some(Proof::Tunnel(Dialling {
        guard,
        alone,
        secrets,
    }))
}

/// The name the secret store holds what `variable` reads under, where it reads it there.
fn stored(variable: &Variable) -> Option<&str> {
    match &variable.holding {
        Holding::Store(name) => Some(name),
        Holding::Crossing(_) | Holding::Withheld => None,
    }
}

impl Proof {
    /// What trying `secret` would do, for a rehearsal, which tries nothing.
    pub(super) fn said(&self, ctx: &Ctx, secret: &str) -> String {
        let Self::Tunnel(dialling) = self;
        let addresses = &ctx.settings.ip_echo;
        let seen = if addresses.is_empty() {
            "nobody is asked where that comes out, as you switched that off".to_owned()
        } else {
            format!("{} is asked where that comes out", addresses.join(" or "))
        };
        format!(
            "{secret} would be tried first: {} is started once in a container of its own and \
             opens the tunnel with it; {seen}",
            dialling.guard,
        )
    }

    /// What `value`, tried as `secret` before it is kept, was seen to do; nothing of it is
    /// written anywhere.
    ///
    /// # Errors
    ///
    /// Its refusal, where it did not hold, where nothing answered, or where it could not be
    /// tried.
    pub(super) async fn tried(
        &self,
        ctx: &Ctx,
        secret: &str,
        value: &Entered,
    ) -> Result<String, Box<Problem>> {
        let Self::Tunnel(dialling) = self;
        dialling.tried(ctx, secret, value).await
    }
}

impl Dialling {
    /// Open the tunnel with `value` as `secret`.
    async fn tried(
        &self,
        ctx: &Ctx,
        secret: &str,
        value: &Entered,
    ) -> Result<String, Box<Problem>> {
        let settings = self.settings(ctx, secret, value)?;
        let run = self
            .run(ctx, &settings)
            .await
            .map_err(|why| Box::new(untried(secret, &why)))?;
        let ran = one_off(ctx.seams.program.as_ref(), ctx.fetching(), &run)
            .await
            .map_err(|why| Box::new(self.unstarted(secret, &why.to_string())))?;
        let came_to = matches!(ran.ended, Ended::Exited(_))
            .then(|| read(&String::from_utf8_lossy(&ran.stdout)))
            .flatten();
        match came_to {
            Some(CameTo::Taken(Some(address))) => {
                Ok(format!("the tunnel opened, and comes out at {address}"))
            }
            Some(CameTo::Taken(None)) if ctx.settings.ip_echo.is_empty() => {
                Ok(UNCHECKED.to_owned())
            }
            Some(CameTo::Taken(None)) => Ok("the tunnel opened".to_owned()),
            Some(CameTo::Refused) => Err(Box::new(refused(secret))),
            Some(CameTo::Silent(why)) => Err(Box::new(unopened(secret, &why))),
            None => Err(Box::new(untried(
                secret,
                &format!("{} did not say what became of its tunnel", self.guard),
            ))),
        }
    }

    /// The engine did not start the container `secret` was to be tried in, for the reason `why`.
    fn unstarted(&self, secret: &str, why: &str) -> Problem {
        let lacking = self
            .alone
            .devices
            .iter()
            .filter_map(|passed| passed.split(':').next())
            .find(|device| why.contains(device));
        let refused = untried(secret, why);
        match lacking {
            Some(device) => Problem {
                remedies: vec![Remedy::new(format!(
                    "This machine does not give the container engine {device}, which a VPN \
                     needs. On Linux, load it, then enter it again"
                ))
                .with_detail("sudo modprobe tun")],
                ..refused
            },
            None => refused,
        }
    }

    /// Every variable the guard is started with, `value` as `secret` and every other secret as
    /// it is held.
    ///
    /// # Errors
    ///
    /// The refusal naming each part of the login that is not held.
    fn settings(
        &self,
        ctx: &Ctx,
        secret: &str,
        value: &Entered,
    ) -> Result<BTreeMap<String, String>, Box<Problem>> {
        let secrets = super::Stores::of(ctx).secrets;
        let mut settings = self.alone.env.clone();
        let mut missing = Vec::new();
        for one in &self.secrets {
            let Some(name) = stored(one) else {
                continue;
            };
            let held = if name == secret {
                Some(value.as_str())
            } else {
                secrets.value(name)
            };
            match held {
                Some(held) => {
                    let text = one
                        .within
                        .as_deref()
                        .map_or_else(|| held.to_owned(), |url| within::written(url, held));
                    settings.insert(one.name.clone(), text);
                }
                None => missing.push(name),
            }
        }
        if missing.is_empty() {
            Ok(settings)
        } else {
            Err(Box::new(half(secret, &missing)))
        }
    }

    /// The one run of the guard's image that tries `settings`.
    ///
    /// # Errors
    ///
    /// Why it cannot be made.
    async fn run(&self, ctx: &Ctx, settings: &BTreeMap<String, String>) -> Result<Run, String> {
        let source = crate::app::project::program_volume(ctx).await?;
        let image = &self.alone.image;
        let start = crate::app::project::image_started(ctx, image).await?;
        let command = if self.alone.command.is_empty() {
            start.command
        } else {
            self.alone.command.clone()
        };
        let own: Vec<String> = start.entrypoint.into_iter().chain(command).collect();
        let kept = self.alone.keeps.iter().map(|at| (at.as_str(), ""));
        Ok(Run {
            image: image.clone(),
            program: Some(WAITING.to_owned()),
            args: arguments(&ctx.settings.ip_echo, &own),
            env: Vec::new(),
            handed: Some(handed(settings)),
            user: None,
            security_opt: SECURITY.map(str::to_owned).to_vec(),
            cap_drop: DROPPED.map(str::to_owned).to_vec(),
            cap_add: self.alone.cap_add.clone(),
            sysctls: BTreeMap::new(),
            devices: self.alone.devices.clone(),
            tmpfs: kept
                .chain(IN_MEMORY)
                .map(|(at, options)| (at.to_owned(), options.to_owned()))
                .collect(),
            pids_limit: i64::from(PROCESSES),
            read_only: false,
            memory: None,
            bound: Some(Bound {
                source,
                target: WAITING_IN.to_owned(),
                read_only: true,
            }),
            within: OPENS_WITHIN + AROUND,
            read_at_most: READ_AT_MOST,
            network: Joined::Outside,
            pull: ctx.fetching().is_some(),
        })
    }
}

/// What is said of a login whose tunnel opened where the operator has lemonfiber ask no address
/// service.
const UNCHECKED: &str = "the VPN took the login; which address it gives was not checked, because \
     you switched that off";

/// What is said of every value that was not kept.
const NOT_KEPT: &str = "It was not kept. Whatever was in force before is still in force.";

/// The refusal, under `code`, of what was entered as `secret`, as `summary` says it.
fn refusal(code: Code, summary: String, remedy: Remedy) -> Problem {
    Problem::new(code, summary, NOT_KEPT, remedy).in_state(State::Guided)
}

/// The provider refused what was entered as `secret`.
fn refused(secret: &str) -> Problem {
    refusal(
        GIVEN_REJECTED,
        format!("Your VPN provider refused the login you entered as {secret}"),
        Remedy::new("Copy it again from your provider's own page, then enter it again"),
    )
}

/// No tunnel opened with what was entered as `secret`, for the reason `why`.
fn unopened(secret: &str, why: &str) -> Problem {
    refusal(
        GIVEN_UNANSWERED,
        format!("No tunnel opened with what you entered as {secret}"),
        Remedy::new(
            "A wrong key and a server that is not there look the same here. Compare the key and \
             the VPN settings with your provider's page",
        ),
    )
    .or_try(Remedy::new(
        "Or enter it again: your provider may have several servers, and the one dialled may be \
         the one that does not answer",
    ))
    .with_detail(why.to_owned())
}

/// What was entered as `secret` could not be tried, for the reason `why`.
fn untried(secret: &str, why: &str) -> Problem {
    refusal(
        GIVEN_UNANSWERED,
        format!("What you entered as {secret} could not be tried"),
        Remedy::new("Check the container engine runs and can fetch images, then enter it again"),
    )
    .with_detail(why.to_owned())
}

/// `secret` is one part of a login whose other parts, `missing`, are not held.
fn half(secret: &str, missing: &[&str]) -> Problem {
    let every: Vec<&str> = std::iter::once(secret)
        .chain(missing.iter().copied())
        .collect();
    refusal(
        HALF_A_LOGIN,
        format!(
            "{secret} is one part of your VPN login, and {} is not given yet",
            missing.join(" and ")
        ),
        Remedy::new("Give them together, so they can be tried together")
            .with_detail(format!("lemonfiber settings set {}", every.join(" "))),
    )
}

#[cfg(test)]
mod tests;
