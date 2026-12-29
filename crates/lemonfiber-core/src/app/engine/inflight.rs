//! What is still coming down when the operator asks to stop.
//!
//! Stopping a form takes its download clients with it, and a torrent at ninety-four
//! per cent does not resume where it left off on every tracker. The operator almost
//! never knows: they are thinking about the form they named, and what is in flight
//! inside it is not visible from the command they typed.
//!
//! So a teardown asks first. What comes back is the clients' own account of what they
//! are working on — a list rather than a count, because "3 downloads active" and a
//! list naming them lead to different decisions, and the one thing an operator wants
//! to know is whether the thing they have been waiting for is among them.
//!
//! Three properties keep this from being worse than no guard at all.
//!
//! **Only the clients the plan would actually stop are asked.** A form holding no
//! download client makes no requests whatsoever, which is what keeps this off the
//! common path: `lemonfiber down tv` should not go to the network to discover it has
//! nothing to go to the network about. A client a plugin the bundle installs brought sits
//! in the stack profile its bundle entry names, so it is among them where
//! that profile stops.
//!
//! **A client that will not answer contributes nothing rather than an alarm.** It is
//! already being torn down, or was never up; either way the honest answer to "what is
//! in flight" from a client that will not say is silence, and blocking a teardown on a
//! service that is not there would be a guard that fires when it is least wanted.
//!
//! **A finished download is not something stopping can interrupt.** Clients keep
//! completed items in the same list they report active ones from, and naming those
//! would be warning about work that is already done.
//!
//! The teardown itself is here too, because letting the downloads finish is the one
//! thing that happens before it: what the operator asked about is inside the command
//! rather than in front of it, so a surface that cannot sit in a loop for an hour
//! reaches the same wait a shell does.

use std::time::Duration;

use crate::app::targets::{chosen_fillers, download_targets, project_directory, read_transfers};
use crate::app::Ctx;
use crate::dashboard::Protocol;
use crate::error::Problem;
use crate::model::LifecycleReport;
use crate::plural::s;
use crate::ports::service::Download;
use crate::stack::closure::{everything, resolve};
use crate::stack::compose::Action;
use crate::wiring::Fillers;
use lemonfiber_manifest::Manifest;

/// Whether a teardown lets what is still coming down finish before it stops.
///
/// Read from the bare flag a surface carries rather than from a name of its own,
/// because that is what all of them have: `--wait` on a command line and a `wait`
/// in a request body are one word that is there or is not. Named rather than left a
/// bare boolean because the field it lands on decides how long a teardown takes,
/// and a `true` at a call site says nothing about which way round that reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "bool")]
pub enum Waiting {
    /// Stop now, interrupting whatever is still coming down.
    #[default]
    Never,
    /// Let anything still coming down finish first.
    ForTheDownloads,
}

impl From<bool> for Waiting {
    fn from(waits: bool) -> Self {
        if waits {
            Self::ForTheDownloads
        } else {
            Self::Never
        }
    }
}

/// One download a teardown would interrupt.
///
/// Carries the protocol as well as the name, because "still downloading" is only
/// half of what an operator needs — the other half is which client to go and look in,
/// and a stack running both has two places it could be.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Unfinished {
    /// Which client has it.
    pub protocol: Protocol,
    /// What it is, as the client names it.
    pub name: String,
    /// How far along, from zero to a hundred.
    pub progress: u8,
}

/// What is still coming down inside what a stop would stop.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct InFlightReport {
    /// Each download still coming down, with how far it has got.
    pub downloads: Vec<Unfinished>,
}

/// What is still coming down inside `forms`, or inside the named `services` of them, as the
/// answer to asking.
pub async fn in_flight_report(ctx: &Ctx, forms: &[String], services: &[String]) -> InFlightReport {
    InFlightReport {
        downloads: in_flight(ctx, forms, services).await,
    }
}

/// Say `again`, that `services` are started again, with how many downloads that interrupts
/// there, and the title of none.
pub(crate) async fn said_interrupting(ctx: &Ctx, again: &str, services: &[String]) {
    let downloads = in_flight(ctx, &[], services).await.len();
    ctx.narrator.say(&interrupting(again, downloads)).await;
}

/// `again`, with how many `downloads` it interrupts.
fn interrupting(again: &str, downloads: usize) -> String {
    match downloads {
        0 => again.to_owned(),
        1 => format!("{again}, which interrupts 1 download"),
        many => format!("{again}, which interrupts {many} downloads"),
    }
}

/// What the download clients inside these forms are still working on: every one the forms
/// hold where `services` names none, and only those it names where it names some.
///
/// Services named with no form are asked wherever they sit, since a stop of a service by name
/// reaches it whatever forms run: a plugin whose every form the stack no longer declares is
/// in no plan, and its services are still running.
///
/// Empty where the forms hold no client, where the clients hold nothing, where none
/// of them will answer, and where the stack cannot be read at all — the cases a
/// teardown should proceed through without comment. Nothing here is worth failing a
/// stop over: this exists to tell an operator something they would want to know, and
/// a guard that cannot find out has nothing to tell them.
pub async fn in_flight(ctx: &Ctx, forms: &[String], services: &[String]) -> Vec<Unfinished> {
    let targets = {
        let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
            return Vec::new();
        };
        let (stopping, beside) = if forms.is_empty() && !services.is_empty() {
            (manifest, installed(ctx))
        } else {
            let Some(held) = held_by(ctx, manifest, forms) else {
                return Vec::new();
            };
            held
        };
        let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
        let fillers = Fillers::of(&stopping, &beside, &chosen_fillers(ctx), project.as_deref())
            .numbered(crate::app::targets::ordinals(ctx));
        download_targets(ctx, &fillers)
            .await
            .into_iter()
            .filter(|target| services.is_empty() || stops(&fillers, &target.service, services))
            .collect::<Vec<_>>()
    };

    // Asked at once rather than one client after another, for the reason the
    // dashboard and the diagnosis both are: these are independent HTTP calls, and an
    // operator waiting to be told whether they can stop should wait for the slowest
    // client rather than for the sum of them. An empty list asks nothing at all.
    let read = futures_util::future::join_all(
        targets
            .iter()
            .map(|target| async move { (target.protocol, read_transfers(target).await) }),
    )
    .await;

    read.into_iter()
        .flat_map(|(protocol, downloads)| {
            downloads
                .into_iter()
                .filter(underway)
                .map(move |download| Unfinished {
                    protocol,
                    name: download.name,
                    progress: download.progress,
                })
        })
        .collect()
}

/// The part of `manifest` that a stop of `forms` stops, every form where none is named, with
/// each plugin that stops with it: none where the forms resolve to no plan.
fn held_by(
    ctx: &Ctx,
    manifest: Manifest,
    forms: &[String],
) -> Option<(Manifest, Vec<crate::plugin::Installed>)> {
    let plan = if forms.is_empty() {
        everything(&manifest, ctx.settings.supported())
    } else {
        resolve(&manifest, forms, ctx.settings.supported())
    };
    let plan = crate::stack::closure::joined(plan.ok()?, &manifest, &joining(ctx));
    let profiles: Vec<String> = plan.profiles.into_iter().collect();
    let mut stopping = manifest;
    stopping
        .services
        .retain(|service| profiles.contains(&service.profile));
    Some((stopping, stopped_beside(ctx, &profiles)))
}

/// Every installed plugin whose services sit in one of `profiles`, and so stop with them:
/// a first-party one in the stack profile its bundle entry names, and any other in its
/// own, which joins the closure of each form it names.
fn stopped_beside(ctx: &Ctx, profiles: &[String]) -> Vec<crate::plugin::Installed> {
    installed(ctx)
        .into_iter()
        .filter(|one| profiles.contains(&crate::plugin::profile_of(one)))
        .collect()
}

/// Every installed plugin, or none where the register cannot be read.
fn installed(ctx: &Ctx) -> Vec<crate::plugin::Installed> {
    crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default()
}

/// Every installed plugin whose services sit in a profile of its own, with the forms it
/// joins: none where the register cannot be read.
pub(super) fn joining(ctx: &Ctx) -> Vec<crate::stack::closure::Joining> {
    crate::plugin::joining(&installed(ctx))
}

/// Whether stopping `services` stops the download client asked at `asked`: the service
/// asked, or the one it stands in front of.
fn stops(fillers: &Fillers, asked: &str, services: &[String]) -> bool {
    let fronted = fillers
        .service(asked)
        .and_then(|adapter| fillers.fronted_by(adapter));
    services
        .iter()
        .any(|named| named == asked || fronted.is_some_and(|upstream| upstream.id == *named))
}

/// Whether a download is still coming down.
fn underway(download: &Download) -> bool {
    download.progress < 100
}

/// How often a wait looks again.
///
/// Ten seconds: long enough that two clients are not being polled at, short enough
/// that whoever is watching the last download finish is not left wondering whether
/// the wait noticed.
const AGAIN: Duration = Duration::from_secs(10);

/// Let anything still downloading finish where that was asked for, then stop.
///
/// The wait runs before the stack is claimed for the teardown, because it can last
/// an hour and a claim held for an hour is a stack nothing else can touch while
/// nothing is happening to it.
pub(crate) async fn teardown(
    ctx: &Ctx,
    forms: &[String],
    wait: Waiting,
) -> Result<LifecycleReport, Box<Problem>> {
    stopped(ctx, forms, &[], wait, &Action::Down).await
}

/// Let anything still downloading inside the named `services` finish where that was asked
/// for, then stop those services and leave the rest of the forms running.
pub(crate) async fn halt(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    wait: Waiting,
) -> Result<LifecycleReport, Box<Problem>> {
    stopped(ctx, forms, services, wait, &Action::Stop(services.to_vec())).await
}

/// `action` carried out on `forms`, once anything still downloading inside `services` of
/// them has finished where that was asked for.
async fn stopped(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    wait: Waiting,
    action: &Action,
) -> Result<LifecycleReport, Box<Problem>> {
    // A rehearsal does not sit through the wait. What it is being asked is what
    // stopping would come to, and the answer is the same whether it is given now or
    // in an hour — so waiting for downloads that are not going to be interrupted
    // would hold a terminal open for an hour to say something it already knows, while
    // signing in to every download client each ten seconds to find it out.
    if wait == Waiting::ForTheDownloads && !ctx.dry_run {
        drained(ctx, forms, services).await;
    }
    super::lifecycle(ctx, forms, action).await
}

/// Hold on until nothing inside these forms, or inside the named `services` of them, is
/// coming down any more.
///
/// The waiting itself rather than the decision to wait: whoever asked has already
/// settled that, and a surface that put the question is not the one that has to sit
/// through the answer. That is what lets a browser ask for it — a request cannot be
/// held open for an hour, and the wait is inside the teardown rather than around it.
///
/// Said again only when the count changes, because a line repeated every ten seconds
/// is one whoever is reading scrolls past — and the one moment it has news is the
/// moment another download finishes.
pub(crate) async fn drained(ctx: &Ctx, forms: &[String], services: &[String]) {
    let mut counted = usize::MAX;
    loop {
        let active = in_flight(ctx, forms, services).await;
        if active.is_empty() {
            ctx.narrator.say("downloads finished — stopping now").await;
            return;
        }
        if active.len() != counted {
            counted = active.len();
            ctx.narrator
                .say(&format!(
                    "waiting for {counted} download{} to finish",
                    s(counted)
                ))
                .await;
        }
        tokio::time::sleep(AGAIN).await;
    }
}

#[cfg(test)]
mod tests;
