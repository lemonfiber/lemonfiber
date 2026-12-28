//! The keys the core mints for a plugin's services to ask it something with, at the door each
//! was minted for: which services hold one, and stopping them.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_manifest::Manifest;

use crate::app::putting_back::Noted;
use crate::app::Ctx;
use crate::config::store::Failure;
use crate::credential::{CoreKey, CoreKeys, Opens, Renewed};
use crate::error::{Diagnose as _, Problem};
use crate::plugin::{Installed, CORE};

/// Every key the core made that opens anything, by what the files of keys hold, whether or not
/// a plugin of `installed`, beside `stack`, brings its service: with why each file that could not
/// be read could not.
pub(crate) fn held(ctx: &Ctx, stack: &Manifest, installed: &[Installed]) -> CoreKeys {
    let renewing = Renewing::of(ctx, stack, installed);
    let files = [
        (crate::notify::events::keyed(ctx), Opens::Events),
        (crate::automations::renderer_keyed(ctx), Opens::Metrics),
    ];
    let mut held = Vec::new();
    let mut unread = Vec::new();
    for (services, opens) in files {
        match services {
            Ok(services) => held.extend(
                services
                    .into_iter()
                    .map(|service| renewing.key(installed, service, opens)),
            ),
            Err(failure) => {
                let problem = failure.problem();
                unread.extend(
                    [Some(problem.summary), problem.detail]
                        .into_iter()
                        .flatten(),
                );
            }
        }
    }
    CoreKeys {
        held,
        unread: (!unread.is_empty()).then(|| unread.join("; ")),
    }
}

/// What makes each service here another key.
struct Renewing {
    /// Each the operator declared unmanaged.
    unmanaged: BTreeSet<String>,
    /// Each that waits to be let through its fence.
    waiting: BTreeSet<String>,
}

impl Renewing {
    /// Of the services of `installed` beside `stack`.
    fn of(ctx: &Ctx, stack: &Manifest, installed: &[Installed]) -> Self {
        Self {
            unmanaged: crate::seed::run::unmanaged(ctx, stack, installed),
            waiting: super::reaching::every(ctx, stack, installed)
                .into_iter()
                .filter(|one| !one.granted)
                .filter_map(|one| one.grant.reaching().map(str::to_owned))
                .collect(),
        }
    }

    /// The key of `service`, one of `installed`'s where one brings it, which opens `opens`.
    fn key(&self, installed: &[Installed], service: String, opens: Opens) -> CoreKey {
        let plugin = bringing(installed, &service);
        CoreKey {
            renewed: self.of_service(plugin, &service),
            revoke: crate::plugin::revoke_command(plugin.unwrap_or(&service), CORE),
            plugin: plugin.map(str::to_owned),
            service,
            opens,
        }
    }

    /// What makes `service`, which `plugin` brings, one.
    fn of_service(&self, plugin: Option<&str>, service: &str) -> Renewed {
        if plugin.is_none() || self.unmanaged.contains(service) {
            Renewed::Nothing
        } else if self.waiting.contains(service) {
            Renewed::LettingThrough
        } else {
            Renewed::Seed
        }
    }
}

/// The key of each of `services`, by what it opens, as the settings and the record of what is
/// installed stand now.
///
/// # Errors
///
/// Where either cannot be read.
pub(crate) async fn described(
    ctx: &Ctx,
    services: impl IntoIterator<Item = (String, Opens)> + Send,
) -> Result<Vec<CoreKey>, Box<Problem>> {
    let ctx = ctx.as_it_stands(false).await?;
    let stack = crate::app::plugins::writing::stack_manifest(&ctx)?;
    let register = crate::app::plugins::read(&ctx)?;
    let installed = register.installed();
    let renewing = Renewing::of(&ctx, &stack, installed);
    Ok(services
        .into_iter()
        .map(|(service, opens)| renewing.key(installed, service, opens))
        .collect())
}

/// The plugin of `installed` that brings `service`.
fn bringing<'a>(installed: &'a [Installed], service: &str) -> Option<&'a str> {
    installed
        .iter()
        .find(|one| one.services.iter().any(|placed| placed.service == service))
        .map(|one| one.plugin.as_str())
}

/// Each key `named` drops: every one of the plugin of that name, and the one of a service of that
/// name nothing installed here brings.
///
/// # Errors
///
/// Where the keys cannot be read.
pub(crate) fn of(
    ctx: &Ctx,
    (stack, installed): (&Manifest, &[Installed]),
    named: &str,
) -> Result<Vec<CoreKey>, Box<Problem>> {
    crate::notify::events::keyed(ctx)
        .and_then(|_| crate::automations::renderer_keyed(ctx))
        .map_err(|failure| Box::new(failure.problem()))?;
    let mut held = held(ctx, stack, installed).held;
    held.retain(|key| key.plugin.as_deref().unwrap_or(&key.service) == named);
    Ok(held)
}

/// What is said of each service of `was`, put back, that is without a key it asks something with,
/// and what makes it one; or that it cannot be told, why.
pub(crate) fn wanting(ctx: &Ctx, was: &Installed) -> Vec<Noted> {
    without(ctx, was).into_iter().map(|(_, one)| one).collect()
}

/// Each service of `was` without a key it asks something with, as it is said, and whether the
/// keys at its door could be read.
fn without(ctx: &Ctx, was: &Installed) -> Vec<(bool, Noted)> {
    let files = [
        (crate::notify::events::keyed(ctx), Opens::Events),
        (crate::automations::renderer_keyed(ctx), Opens::Metrics),
    ];
    let mut without = Vec::new();
    for (keyed, door) in files {
        let asking = asking(was).into_iter().filter(|(_, opens)| *opens == door);
        for (service, _) in asking {
            let because = match &keyed {
                Ok(keyed) if keyed.iter().any(|one| one == service) => continue,
                Ok(_) => cured(ctx, &was.plugin, service),
                Err(failure) => format!(
                    "whether it holds a key could not be read, and lemonfiber answers to none until \
                     it can: {}",
                    said(failure.problem())
                ),
            };
            let one = Noted {
                target: service.to_owned(),
                because,
            };
            without.push((keyed.is_ok(), one));
        }
    }
    without
}

/// Stop every key of `going`, which goes off this machine.
///
/// # Errors
///
/// Where a key could not be taken away, naming whose may still work, and beneath it each
/// service whose key did go.
pub(crate) fn taken(ctx: &Ctx, going: &Installed) -> Result<(), Box<Problem>> {
    dropped(ctx, going, None).map_err(|why| {
        let gone = without(ctx, going).into_iter().filter(|(read, _)| *read);
        beneath(why, gone.map(|(_, one)| one).collect())
    })
}

/// `why` an act that stopped the keys of `going` was refused, and beneath it each service of it
/// still installed that is without one, with what makes it one.
pub(crate) fn unkeyed(ctx: &Ctx, going: &Installed, why: Box<Problem>) -> Box<Problem> {
    beneath(why, standing(ctx, going))
}

/// What is said of each service of `going` without a key where it is still installed: of the
/// version the record names, and of `going` itself where the record cannot be read.
pub(crate) fn standing(ctx: &Ctx, going: &Installed) -> Vec<Noted> {
    match crate::app::plugins::read(ctx) {
        Ok(register) => register
            .holds(&going.plugin)
            .map(|held| wanting(ctx, held))
            .unwrap_or_default(),
        Err(_) => wanting(ctx, going),
    }
}

/// `why`, with each of `noted` said beneath it.
fn beneath(why: Box<Problem>, noted: Vec<Noted>) -> Box<Problem> {
    if noted.is_empty() {
        return why;
    }
    let said: Vec<String> = why
        .detail
        .iter()
        .cloned()
        .chain(
            noted
                .into_iter()
                .map(|one| format!("{}: {}", one.target, one.because)),
        )
        .collect();
    Box::new(why.with_detail(said.join("; ")))
}

/// What makes `service` of `plugin`, which holds no key, one.
fn cured(ctx: &Ctx, plugin: &str, service: &str) -> String {
    let read = crate::app::plugins::writing::stack_manifest(ctx)
        .and_then(|stack| Ok((stack, crate::app::plugins::read(ctx)?)));
    let cure = match read {
        Err(problem) => format!(
            "and what it needs for one could not be read: {}",
            said(*problem)
        ),
        Ok((stack, register)) => {
            let renewing = Renewing::of(ctx, &stack, register.installed());
            match renewing.of_service(Some(plugin), service) {
                Renewed::Seed => "and lemonfiber seed makes it one".to_owned(),
                Renewed::LettingThrough => format!(
                    "and gets one once you let it through its fence: {}",
                    crate::plugin::grant_command(plugin, CORE)
                ),
                Renewed::Nothing => {
                    "and you declared it unmanaged, so lemonfiber makes it none".to_owned()
                }
            }
        }
    };
    format!("it holds no key lemonfiber answers to, {cure}")
}

/// What `problem` says happened, with its detail.
pub(crate) fn said(problem: Problem) -> String {
    [Some(problem.summary), problem.detail]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(": ")
}

/// Stop every key of `services`, at every door, whatever became of the one before.
///
/// # Errors
///
/// Where a key could not be taken away.
pub(crate) fn ended(ctx: &Ctx, services: &[&str]) -> Result<(), Failure> {
    let told = crate::notify::events::forgotten(ctx, services);
    let drawn = crate::automations::renderer_forgotten(ctx, services);
    told.and(drawn)
}

/// A service and what a key of it opens.
pub(crate) type Keyed<'a> = (&'a str, Opens);

/// Stop each of `keys`, every one of them `plugin`'s.
///
/// # Errors
///
/// Where a key could not be taken away, naming whose may still work.
pub(crate) fn revoked(ctx: &Ctx, plugin: &str, keys: &[CoreKey]) -> Result<(), Box<Problem>> {
    let keyed: Vec<Keyed<'_>> = keys
        .iter()
        .map(|key| (key.service.as_str(), key.opens))
        .collect();
    stopped(ctx, plugin, &keyed)
}

/// Stop every key of a service of `was` that `now` does not bring, or brings without what the
/// core mints a key for, whatever it was granted.
///
/// # Errors
///
/// Where a key could not be taken away, naming whose may still work.
pub(crate) fn dropped(
    ctx: &Ctx,
    was: &Installed,
    now: Option<&Installed>,
) -> Result<(), Box<Problem>> {
    let kept: Vec<Keyed<'_>> = now.map(asking).unwrap_or_default();
    let gone: Vec<Keyed<'_>> = asking(was)
        .into_iter()
        .filter(|one| !kept.contains(one))
        .collect();
    stopped(ctx, &was.plugin, &gone)
}

/// Each service of `one` the core mints a key for, with what it opens: telling the core what
/// happened, or reading its numbers.
pub(crate) fn asking(one: &Installed) -> Vec<Keyed<'_>> {
    let mut asking = Vec::new();
    for placed in &one.services {
        let service = placed.service.as_str();
        if crate::notify::events::tells(&placed.speaks).is_some() {
            asking.push((service, Opens::Events));
        }
        if lemonfiber_contract::speaks(&placed.speaks, render::CAPABILITY, render::MAJOR) {
            asking.push((service, Opens::Metrics));
        }
    }
    asking
}

/// Stop each of `keys`, `plugin`'s, at the door it opens, whatever became of the other door.
///
/// # Errors
///
/// Where one could not be taken away, naming the services at that door.
fn stopped(ctx: &Ctx, plugin: &str, keys: &[Keyed<'_>]) -> Result<(), Box<Problem>> {
    let at = |door: Opens| -> Vec<&str> {
        keys.iter()
            .filter(|(_, opens)| *opens == door)
            .map(|(service, _)| *service)
            .collect()
    };
    let (telling, drawing) = (at(Opens::Events), at(Opens::Metrics));
    let told = forgotten(crate::notify::events::forgotten, ctx, plugin, &telling);
    let drawn = forgotten(
        crate::automations::renderer_forgotten,
        ctx,
        plugin,
        &drawing,
    );
    told.and(drawn)
}

/// Have `forgetting` forget the key of each of `services`, `plugin`'s, nothing asked of it where
/// there are none.
fn forgotten(
    forgetting: fn(&Ctx, &[&str]) -> Result<(), Failure>,
    ctx: &Ctx,
    plugin: &str,
    services: &[&str],
) -> Result<(), Box<Problem>> {
    if services.is_empty() {
        return Ok(());
    }
    forgetting(ctx, services)
        .map_err(|failure| Box::new(may_still_work(plugin, services, &failure)))
}

/// What an act on `plugin` is refused with where `failure` left a key of `services` standing.
fn may_still_work(plugin: &str, services: &[&str], failure: &Failure) -> Problem {
    let services: Vec<String> = services.iter().map(|one| crate::text::plain(one)).collect();
    Problem {
        meaning: format!(
            "The key lemonfiber made for {} could not be taken away and may still open what it \
             opened. {} stays on this machine.",
            services.join(", "),
            crate::text::plain(plugin)
        ),
        ..failure.problem()
    }
}

#[cfg(test)]
mod tests;
