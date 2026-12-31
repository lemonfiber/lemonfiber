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

use lemonfiber_manifest::container::within;
use lemonfiber_manifest::Manifest;

use crate::app::engine::registry::one_off;
use crate::app::{Ctx, Entered};
use crate::error::codes::cred::{GIVEN_REJECTED, GIVEN_UNANSWERED};
use crate::error::codes::setting::{HALF_A_LOGIN, SETTINGS_MOVED};
use crate::error::{Code, Problem, Remedy, State};
use crate::fence::trying::{arguments, handed, read, CameTo, OPENS_WITHIN};
use crate::fence::{WAITING, WAITING_IN};
use crate::model::Wanted;
use crate::platform::Environment;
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
    /// Each of them it does not start without.
    needed: Vec<String>,
}

/// A login that held when it was tried: what it was seen to do, and everything it was tried
/// with, which is kept in memory alone.
pub(super) struct Tried {
    /// What it was seen to do.
    said: String,
    /// The image it was tried in.
    image: String,
    /// Every variable the guard was started with, its secrets among them.
    settings: BTreeMap<String, String>,
}

/// Every value given in one act, by the secret it is given for.
pub(super) type Given<'a> = BTreeMap<&'a str, &'a Entered>;

/// What `secret` is proven by where it can be tried before it is kept, `resolved` answering the
/// settings it is tried with; nothing where nothing tries it, and where the guard is handed it
/// only under settings that do not hold.
pub(super) fn proven_by(
    ctx: &Ctx,
    stack: (&Manifest, &[Installed]),
    resolved: &Resolved,
    secret: &str,
) -> Option<Proof> {
    login(ctx, stack, resolved).filter(|proof| proof.parts().contains(&secret))
}

/// What proves the login of the egress guard in force, `resolved` answering its settings;
/// nothing where there is no guard, or none that signs in.
pub(super) fn login(
    ctx: &Ctx,
    (manifest, installed): (&Manifest, &[Installed]),
    resolved: &Resolved,
) -> Option<Proof> {
    let guard = crate::app::setup::guards(ctx, manifest, installed)?;
    let (_, _, secrets) = super::files::every_file(Some(manifest), installed, resolved)
        .into_iter()
        .find(|(service, _, _)| *service == guard)?;
    if !secrets.iter().any(|one| stored(one).is_some()) {
        return None;
    }
    let alone =
        resolved.project(|reading| crate::project::alone(manifest, installed, &guard, reading))?;
    let needed =
        super::waiting::waiting(manifest, installed, &|name| resolved.setting(name), &|_| {
            false
        })
        .into_iter()
        .filter(|one| one.service == guard)
        .flat_map(|one| one.wants)
        .filter_map(|want| match want {
            Wanted::Secret { secret } => Some(secret),
            _ => None,
        })
        .collect();
    Some(Proof::Tunnel(Dialling {
        guard,
        alone,
        secrets,
        needed,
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
    /// Every secret the login is made of, by the name each is entered as.
    pub(super) fn parts(&self) -> Vec<&str> {
        let Self::Tunnel(dialling) = self;
        dialling.secrets.iter().filter_map(stored).collect()
    }

    /// Each part the guard does not start without.
    pub(super) fn needed(&self) -> Vec<&str> {
        let Self::Tunnel(dialling) = self;
        dialling.needed.iter().map(String::as_str).collect()
    }

    /// What trying `secrets` together would do, for a reading, which tries nothing.
    pub(super) fn said(&self, ctx: &Ctx, secrets: &[&str]) -> String {
        let Self::Tunnel(dialling) = self;
        let addresses = &ctx.settings.ip_echo;
        let seen = if addresses.is_empty() {
            "nobody is asked where that comes out, as you switched that off".to_owned()
        } else {
            format!("{} is asked where that comes out", addresses.join(" or "))
        };
        format!(
            "{} would be tried first: {} is started once in a container of its own and opens \
             the tunnel with it, which can take up to {}; {seen}",
            secrets.join(" and "),
            dialling.guard,
            longest(),
        )
    }

    /// What `given`, tried together before any of it is kept, was seen to do; nothing of it is
    /// written anywhere.
    ///
    /// # Errors
    ///
    /// Its refusal, where it did not hold, where nothing answered, or where it could not be
    /// tried.
    pub(super) async fn tried(&self, ctx: &Ctx, given: &Given<'_>) -> Result<Tried, Box<Problem>> {
        let Self::Tunnel(dialling) = self;
        let settings = dialling.settings(ctx, given)?;
        Ok(Tried {
            said: dialling.tried(ctx, given, &settings).await?,
            image: dialling.alone.image.clone(),
            settings,
        })
    }

    /// What `tried` was seen to do, where it tried exactly what keeping `given` would have the
    /// guard started with now.
    ///
    /// # Errors
    ///
    /// The refusal where anything it was tried with has moved since, or where nothing was
    /// tried.
    pub(super) fn holds(
        &self,
        ctx: &Ctx,
        given: &Given<'_>,
        tried: Option<&Tried>,
    ) -> Result<String, Box<Problem>> {
        let Self::Tunnel(dialling) = self;
        let settings = dialling.settings(ctx, given)?;
        tried
            .filter(|tried| tried.image == dialling.alone.image && tried.settings == settings)
            .map(Tried::said)
            .ok_or_else(|| Box::new(outdated()))
    }
}

impl Tried {
    /// What it was seen to do.
    pub(super) fn said(&self) -> String {
        self.said.clone()
    }
}

impl Dialling {
    /// Open the tunnel with `given`, the guard started with `settings`.
    async fn tried(
        &self,
        ctx: &Ctx,
        given: &Given<'_>,
        settings: &BTreeMap<String, String>,
    ) -> Result<String, Box<Problem>> {
        let secret = &given.keys().copied().collect::<Vec<_>>().join(" and ");
        if let Some(fetches) = fetching::said(ctx, &self.alone.image).await {
            ctx.narrator.say(&fetches).await;
        }
        ctx.narrator
            .say(&format!(
                "Trying the VPN login you entered. This can take up to {}.",
                longest()
            ))
            .await;
        let run = self
            .run(ctx, settings)
            .await
            .map_err(|why| Box::new(untried(secret, &why)))?;
        let ran = one_off(ctx.seams.program.as_ref(), ctx.fetching(), &run)
            .await
            .map_err(|why| Box::new(self.unstarted(ctx, secret, &why.to_string())))?;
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
    fn unstarted(&self, ctx: &Ctx, secret: &str, why: &str) -> Problem {
        let lacking = self
            .alone
            .devices
            .iter()
            .filter_map(|passed| passed.split(':').next())
            .find(|device| why.contains(device));
        let refused = untried(secret, why);
        match lacking {
            Some(device) => Problem {
                remedies: vec![undevised(ctx.environment, device)],
                ..refused
            },
            None => refused,
        }
    }

    /// Every variable the guard is started with, each secret as it is `given`, and as it is held
    /// where it is not.
    ///
    /// # Errors
    ///
    /// The refusal naming each part of the login the guard needs that is not held.
    fn settings(
        &self,
        ctx: &Ctx,
        given: &Given<'_>,
    ) -> Result<BTreeMap<String, String>, Box<Problem>> {
        let secrets = super::Stores::of(ctx).secrets;
        let mut settings = self.alone.env.clone();
        let mut missing = Vec::new();
        for one in &self.secrets {
            let Some(name) = stored(one) else {
                continue;
            };
            let entered = given.get(name).map(|value| value.as_str());
            match entered.or_else(|| secrets.value(name)) {
                Some(held) => {
                    let text = one
                        .within
                        .as_deref()
                        .map_or_else(|| held.to_owned(), |url| within::written(url, held));
                    settings.insert(one.name.clone(), text);
                }
                None if self.needed.iter().any(|one| one == name) => missing.push(name),
                None => {}
            }
        }
        if missing.is_empty() {
            Ok(settings)
        } else {
            let given: Vec<&str> = given.keys().copied().collect();
            Err(Box::new(half(&given, &missing, &[])))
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

/// The longest a try takes, as it is said to whoever waits for it.
fn longest() -> String {
    format!("{} minutes", OPENS_WITHIN.as_secs().div_ceil(60))
}

/// The way on for a machine whose engine has no `device`, which making a tunnel takes: only
/// where the engine runs on this machine itself is it this machine's to load.
fn undevised(environment: Environment, device: &str) -> Remedy {
    if environment == Environment::LinuxNative {
        Remedy::new(format!(
            "This machine has no {device}, which a VPN needs. Load it, then enter the login again"
        ))
        .with_detail("sudo modprobe tun")
    } else {
        Remedy::new(format!(
            "Your container engine runs in a machine of its own, which has no {device}, and a \
             VPN needs it. Only the engine can give it: update it, then enter the login again"
        ))
    }
}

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

/// What a login was tried with is not what it would be kept with any more.
fn outdated() -> Problem {
    refusal(
        SETTINGS_MOVED,
        "The VPN settings changed while your login was being tried".to_owned(),
        Remedy::new("Enter it again, so it is tried with the settings as they are now"),
    )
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

/// `given` is one part of a login whose other parts, `missing`, are not given, in an act that
/// moves each of `values`, as it is written on the command line.
pub(super) fn half(given: &[&str], missing: &[&str], values: &[String]) -> Problem {
    refusal(
        HALF_A_LOGIN,
        format!(
            "{} is one part of your VPN login, and {} is not given",
            given.join(" and "),
            missing.join(" and ")
        ),
        Remedy::new("Give them together, so they can be tried together")
            .with_detail(together(values, &[given, missing].concat())),
    )
}

/// The act that moves each of `values`, as it is written on the command line, together with
/// the login made of `secrets`.
pub(super) fn together(values: &[String], secrets: &[&str]) -> String {
    let named = secrets.iter().map(|secret| (*secret).to_owned());
    let words: Vec<String> = values.iter().cloned().chain(named).collect();
    format!("lemonfiber settings set {}", words.join(" "))
}

mod fetching;

#[cfg(test)]
pub(super) mod tests;
