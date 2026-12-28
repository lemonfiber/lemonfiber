//! The operator's approval that lets a plugin's services reach the core from behind their
//! fences, first-party or not: `core@<plugin>`. Which services need it, what an act without it
//! is refused with, and giving and ending it.
//!
//! A fence refuses this machine whole, the core among it. The approval opens the fence of each
//! such service to the one address and port the core listens on for the stack, and ending it
//! closes them again and stops the keys the core minted for them.

use lemonfiber_manifest::Manifest;

use super::super::Ctx;
use super::{journalled, no_grant, GIVING, REVOKING};
use crate::app::plugins::{offering, writing, Consent};
use crate::credential::{CoreReached, Given, Granted, Revoked};
use crate::error::codes::plugin::{CORE_UNAPPROVED, UNAPPROVED};
use crate::error::{Diagnose as _, Problem, Remedy, State};
use crate::notify::events::Served;
use crate::plugin::{grant_approval, grant_command, purpose, Grant, Installed, Register, CORE};
use crate::ports::docker::Lifecycle;

/// One service that reaches the core from behind its fence, and whether the operator lets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reaching {
    /// The plugin that brings it.
    pub(crate) plugin: String,
    /// The grant it needs, or the one it holds.
    pub(crate) grant: Grant,
    /// Whether the plugin holds it.
    pub(crate) granted: bool,
}

/// Each service of `installed` that reaches the core from behind its fence, beside `stack` and
/// under the fillers the operator chose, and whether the operator lets it.
pub(crate) fn every(ctx: &Ctx, stack: &Manifest, installed: &[Installed]) -> Vec<Reaching> {
    let chosen = crate::app::targets::chosen_fillers(ctx);
    crate::app::project::reaching_the_core(ctx, stack, installed, &chosen)
        .into_iter()
        .map(|(plugin, need)| {
            let held = installed
                .iter()
                .find(|one| one.plugin == plugin)
                .and_then(|one| one.granted.iter().find(|held| held.alike(&need)));
            Reaching {
                granted: held.is_some(),
                grant: held.cloned().unwrap_or(need),
                plugin,
            }
        })
        .collect()
}

/// [`every`] as the stack and the record of what is installed read now.
///
/// # Errors
///
/// Where either cannot be read.
pub(crate) fn every_here(ctx: &Ctx) -> Result<Vec<Reaching>, Box<Problem>> {
    let stack = writing::stack_manifest(ctx)?;
    let register = crate::app::plugins::read(ctx)?;
    Ok(every(ctx, &stack, register.installed()))
}

/// Where `services`, which one connection to the core is made for, reach it: at the one
/// address their fences are opened to where `reaching` has any of them behind one, and where
/// every other service reaches it otherwise.
///
/// # Errors
///
/// What the connection is left as: not granted where the operator does not let one of them
/// reach the core, and unmatched, saying why, where the core has no address for them.
pub(crate) fn reached(
    ctx: &Ctx,
    reaching: &[Reaching],
    services: &[&str],
) -> Result<Served, crate::seed::State> {
    let behind: Vec<&Reaching> = reaching
        .iter()
        .filter(|one| {
            one.grant
                .reaching()
                .is_some_and(|service| services.contains(&service))
        })
        .collect();
    if let Some(waiting) = behind.iter().find(|one| !one.granted) {
        return Err(crate::seed::State::NotGranted {
            credential: CORE.to_owned(),
            cure: grant_command(&waiting.plugin, CORE),
        });
    }
    if behind.is_empty() {
        crate::notify::events::served(ctx)
    } else {
        crate::notify::events::behind_a_fence(ctx)
    }
    .map_err(|reason| crate::seed::State::Unmatched { reason })
}

/// Each of `grants` letting a service reach the core, as a sentence names it.
fn named<'a>(grants: impl IntoIterator<Item = &'a Grant>) -> Vec<String> {
    grants
        .into_iter()
        .filter_map(|grant| {
            Some(format!(
                "{} ({}, to {})",
                crate::text::plain(grant.reaching()?),
                crate::text::plain(&grant.serves),
                purpose(&grant.serves)
            ))
        })
        .collect()
}

/// `refused`, or where what `consent` left out is letting `would`'s services reach the core,
/// the refusal that says which, for what, what stands in their way and what approves it.
pub(crate) fn refusing(
    would: &Installed,
    consent: &Consent,
    refused: Box<Problem>,
) -> Box<Problem> {
    let Some(approval) = would.asks_for_the_core() else {
        return refused;
    };
    if refused.code != UNAPPROVED || consent.approved.contains(&approval) {
        return refused;
    }
    let plugin = crate::text::plain(&would.plugin);
    let refusal = Problem::new(
        CORE_UNAPPROVED,
        format!("{plugin} has to reach lemonfiber, and only you can let it"),
        format!(
            "Nothing was installed or changed. Reaching lemonfiber: {}. Each runs behind a \
             fence, which keeps it off the internet, your network and this machine, lemonfiber \
             among it. Approving {approval} opens that fence to the one address and port \
             lemonfiber answers the stack on, and to nothing else.",
            named(&would.granted).join(", ")
        ),
        Remedy::new(format!(
            "Answer the offer again with {approval} approved beside it, or leave {plugin} as it \
             is: it cannot be declined, since {plugin} does nothing without it"
        )),
    )
    .in_state(State::Guided);
    let missing = refused
        .remedies
        .iter()
        .find_map(|remedy| remedy.detail.clone())
        .unwrap_or(approval);
    Box::new(refusal.with_detail(format!("not approved: {missing}")))
}

/// Why a start does not install `would`, where letting one of its services reach the core is
/// the operator's to approve, which a start never does.
pub(crate) fn never_by_a_start(would: &Installed) -> Option<String> {
    let approval = would.asks_for_the_core()?;
    let plugin = crate::text::plain(&would.plugin);
    Some(format!(
        "{plugin} reaches lemonfiber from behind its fence, with {}, and no start approves that: \
         install it yourself with lemonfiber plugin install {plugin}, approving {approval}",
        named(&would.granted).join(", ")
    ))
}

/// Refuse `would` where one of its recipes asks for an approval written as letting it reach the
/// core is, which no manifest may ask for.
///
/// # Errors
///
/// Naming the approval, where one does.
pub(crate) fn unasked_by_its_manifest(would: &Installed) -> Result<(), Box<Problem>> {
    let approval = grant_approval(CORE, &would.plugin);
    if !crate::plugin::Recipe::approvals(&would.recipes).contains(&approval.as_str()) {
        return Ok(());
    }
    let plugin = crate::text::plain(&would.plugin);
    Err(Box::new(
        Problem::new(
            CORE_UNAPPROVED,
            format!("{plugin} asks for {approval} itself, which no plugin may"),
            "Nothing was installed or changed. That approval lets a plugin's services reach \
             lemonfiber from behind their fences, and a recipe of this one names a value so \
             that approving it would read the same.",
            Remedy::new(format!(
                "Take it up with whoever published {plugin}: no value a recipe carries to \
                 {plugin} may be called {CORE}"
            )),
        )
        .in_state(State::Guided),
    ))
}

/// Stop the keys the core minted for each service `ended` let reach it and no grant of
/// `standing` still does.
///
/// # Errors
///
/// Where a key cannot be taken away, naming that it still works.
pub(crate) fn keys_ended(
    ctx: &Ctx,
    ended: &[Grant],
    standing: &[Grant],
) -> Result<(), Box<Problem>> {
    let services: Vec<&str> = ended
        .iter()
        .filter(|grant| !standing.iter().any(|one| one.alike(grant)))
        .filter_map(Grant::reaching)
        .collect();
    if services.is_empty() {
        return Ok(());
    }
    crate::notify::events::forgotten(ctx, &services)
        .and_then(|()| crate::automations::renderer_forgotten(ctx, &services))
        .map_err(|failure| Box::new(failure.problem()))
}

/// The grants of `one` letting its services reach the core.
fn held(one: Option<&Installed>) -> Vec<Grant> {
    one.iter()
        .flat_map(|one| &one.granted)
        .filter(|grant| grant.reaching().is_some())
        .cloned()
        .collect()
}

/// The service each of `grants` lets reach the core.
fn services(grants: &[Grant]) -> Vec<String> {
    grants
        .iter()
        .filter_map(Grant::reaching)
        .map(str::to_owned)
        .collect()
}

/// What giving or ending `grants`, which create `services` again, is offered as.
fn offered(grants: &[Grant], services: &[String]) -> String {
    crate::agreement::parted(&[
        &[&serde_json::to_string(grants).unwrap_or_default()],
        &[&services.join("\n")],
    ])
}

/// End every grant letting a service of `plugin` reach the core, or say what ending them would
/// do where no offer is answered or this is a rehearsal, with the record as it then stands.
///
/// The keys the core minted for those services stop working first, so nothing is told or drawn
/// with them whatever becomes of the rest; then each fence is created again closed, its service
/// with it.
///
/// # Errors
///
/// Where the record cannot be read, the plugin holds no such grant, the offer moved, or the
/// journal, a key or the record cannot be written.
pub(crate) async fn revoke(
    ctx: &Ctx,
    plugin: &str,
    agreement: Option<&str>,
) -> Result<(Revoked, Register), Box<Problem>> {
    let mut register = crate::app::plugins::read(ctx)?;
    let one = register.holds(plugin);
    let ending = held(one);
    let Some(first) = ending.first() else {
        return Err(Box::new(no_grant(plugin, CORE, one, &[])));
    };
    let restarts = services(&ending);
    let offer = offered(&ending, &restarts);
    let mut revoked = Revoked {
        grant: Granted::of(plugin, first),
        restarts,
        agreement: offer.clone(),
        ended: false,
        held: false,
        rotate: None,
        unrestarted: None,
    };
    if !offering::acting(ctx, &answering(agreement), plugin, &offer, &REVOKING, &[])? {
        return Ok((revoked, register));
    }
    journalled(ctx, plugin, &ending, &[], ctx.stamp())?;
    for grant in &ending {
        register.regrant(plugin, grant, false);
    }
    crate::app::record::keep(crate::app::plugins::kept_at(ctx).as_deref(), &register)?;
    revoked.unrestarted = created_again(ctx, &revoked.restarts).await;
    revoked.ended = true;
    Ok((revoked, register))
}

/// Let every service of `plugin` that reaches the core from behind its fence do so, or say what
/// that would do where no offer is answered or this is a rehearsal, with the record as it then
/// stands.
///
/// The core listens for them before their fences are created again, opened to where it does, and
/// each connection is made at once.
///
/// # Errors
///
/// Where the stack or the record cannot be read, no service of the plugin waits to be let, the
/// offer moved, or the journal or the record cannot be written.
pub(crate) async fn grant(
    ctx: &Ctx,
    plugin: &str,
    agreement: Option<&str>,
) -> Result<(Given, Register), Box<Problem>> {
    let mut register = crate::app::plugins::read(ctx)?;
    let stack = writing::stack_manifest(ctx)?;
    let waiting: Vec<Grant> = every(ctx, &stack, register.installed())
        .into_iter()
        .filter(|one| one.plugin == plugin && !one.granted)
        .map(|one| one.grant)
        .collect();
    let Some(first) = waiting.first() else {
        return Err(Box::new(no_grant(
            plugin,
            CORE,
            register.holds(plugin),
            &[],
        )));
    };
    let restarts = services(&waiting);
    let offer = offered(&waiting, &restarts);
    let mut given = Given {
        grant: Granted::waiting(plugin, first),
        restarts,
        agreement: offer.clone(),
        given: false,
        unrestarted: None,
        core: None,
    };
    if !offering::acting(ctx, &answering(agreement), plugin, &offer, &GIVING, &[])? {
        return Ok((given, register));
    }
    let stamp = ctx.stamp();
    let giving = super::approved(&waiting, Some(stamp));
    let listening = crate::listener::readied(ctx, &stack, register.installed()).await;
    journalled(ctx, plugin, &[], &giving, stamp)?;
    for grant in &giving {
        register.regrant(plugin, grant, true);
    }
    crate::app::record::keep(crate::app::plugins::kept_at(ctx).as_deref(), &register)?;
    given.unrestarted = created_again(ctx, &given.restarts).await;
    if let Some(first) = giving.first() {
        given.grant = Granted::of(plugin, first);
    }
    given.given = true;
    given.core = Some(connected(ctx, plugin, listening).await);
    Ok((given, register))
}

/// The answer `agreement` gives to an offer, with nothing approved beside it.
fn answering(agreement: Option<&str>) -> Consent {
    Consent {
        agreement: agreement.map(str::to_owned),
        ..Consent::default()
    }
}

/// What each connection of `plugin` to the core came to, made now that its services run, while
/// `listening` has the core listen for them; let go of then, saying what has to run from here
/// on for the core to answer them.
pub(crate) async fn connected(
    ctx: &Ctx,
    plugin: &str,
    listening: Result<Option<crate::listener::Served>, String>,
) -> CoreReached {
    let wirings = crate::seed::run::told_the_core(ctx, plugin).await;
    let (closed, owed) = match listening {
        Err(why) => (Some(why), None),
        Ok(None) => (None, None),
        Ok(Some(served)) => {
            let closed = crate::listener::opening(ctx).err();
            let ending = crate::listener::outlasting(ctx, served).await.err();
            (closed, ending.map(|why| unanswered(plugin, &wirings, &why)))
        }
    };
    CoreReached {
        closed,
        wirings,
        owed,
    }
}

/// Let go of what an install of `would` `asked` the machine for: [`connected`] first where one of
/// its services is let reach the core and none of `awaits` keeps them from running, and
/// otherwise saying where nothing answers the stack from here on.
pub(crate) async fn let_go(
    ctx: &Ctx,
    would: &Installed,
    awaits: &[String],
    asked: crate::app::project::Asked,
) -> Option<CoreReached> {
    if !awaits.is_empty() || would.asks_for_the_core().is_none() {
        asked.let_go(ctx).await;
        return None;
    }
    Some(connected(ctx, &would.plugin, asked.listening.transpose()).await)
}

/// [`connected`] for `would`, which `after` records in place of another version of it, with the
/// core listening for as long as that takes; nothing where none of its services is let reach
/// the core.
pub(crate) async fn reconnected(
    ctx: &Ctx,
    stack: &Manifest,
    after: &Register,
    would: &Installed,
) -> Option<CoreReached> {
    would.asks_for_the_core()?;
    let listening = crate::listener::readied(ctx, stack, after.installed()).await;
    Some(connected(ctx, &would.plugin, listening).await)
}

/// What an act that listened for `plugin` ends on, where nothing listens for it once the act has
/// ended, for `why`.
fn unanswered(plugin: &str, wirings: &[crate::seed::Wiring], why: &str) -> String {
    let plugin = crate::text::plain(plugin);
    let hosted = crate::listener::HOSTED;
    let cure = if why.contains(hosted) {
        String::new()
    } else {
        format!("; {hosted} has it answered for as long as this machine runs")
    };
    let made = if wirings.is_empty() {
        ""
    } else {
        ", whatever this command connected"
    };
    format!(
        "From here on {plugin} gets nothing from lemonfiber and tells it nothing{made}: {why}{cure}"
    )
}

/// Create each of `services` again where it or its fence runs, on the project as its grants now
/// have it written: why not, where one was not, or what runs could not be read.
async fn created_again(ctx: &Ctx, services: &[String]) -> Option<String> {
    let running = match ctx.seams.engine.list(&ctx.settings.project).await {
        Ok(containers) => containers,
        Err(why) => return Some(crate::settings::unread(&why)),
    };
    let up = |id: &str| {
        running.iter().any(|container| {
            container.service == id
                && matches!(
                    container.lifecycle,
                    Lifecycle::Running | Lifecycle::Restarting
                )
        })
    };
    let again: Vec<String> = services
        .iter()
        .filter(|service| up(service) || up(&crate::fence::of(service)))
        .cloned()
        .collect();
    if again.is_empty() {
        return None;
    }
    crate::settings::restarted(ctx, &again).await
}

pub(crate) mod standing;

#[cfg(test)]
mod tests;
