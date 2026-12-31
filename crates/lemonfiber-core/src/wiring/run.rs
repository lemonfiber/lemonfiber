//! Reading what this stack wires to what, and changing which service fills a thing.
//!
//! Two operations on one subject. The listing is a read of the manifest and of the
//! one setting that records a choice; the substitution writes that setting and
//! journals it, having first worked out what it would cost.
//!
//! Worked out *first* and in full, which is the rule the reconfiguration path keeps
//! for the same reason: an operator told afterwards that something stopped being
//! filled has been told about a thing they can no longer choose.

mod bringing;
mod unasked;
mod unserved;

use lemonfiber_contract::capabilities::{identity::source, media::serve};

use crate::app::plugins::writing;
use crate::error::{Problem, Remedy};
use crate::settings::restarting::Unrestarted;

use super::Refused;
use crate::app::plugins::guarding::{rehearsed, taken_alone};
use crate::app::Ctx;
use crate::error::codes::wire::{
    ALREADY_FILLS, CANNOT_FILL, CHOICE_UNWRITABLE, MEDIA_SHARED, NO_SUCH_FILLER, UNREASONABLE,
    VPN_DECLINED, WIRING_MOVED,
};
use crate::error::Diagnose;
use crate::model::{SubstitutionReport, WiringReport};

/// The capability of the one renderer the core hands a key to.
const RENDERS: &str = lemonfiber_contract::capabilities::metrics::render::CAPABILITY;

/// Read what reaches what, or change one of those links.
///
/// The two arrive as one command because they are two things asked of one subject,
/// and a dispatcher that split them would put the listing and the change in
/// different parts of the same list.
///
/// # Errors
///
/// Whatever the operation asked for returns.
pub(crate) async fn wiring(
    ctx: &Ctx,
    asked: &crate::app::Linking,
) -> Result<crate::app::Outcome, Box<Problem>> {
    match asked {
        crate::app::Linking::Read => listing(ctx).map(crate::app::Outcome::Wiring),
        crate::app::Linking::Fill(filling) => substituting(ctx, filling)
            .await
            .map(crate::app::Outcome::Substitution),
    }
}

/// What this stack wires to what, and what nothing fills.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when the stack cannot be read, or
/// when what it declares does not hold together. Boxed as the listings beside it are.
pub fn listing(ctx: &Ctx) -> Result<WiringReport, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;

    // What is installed is read with the stack, because a plugin's service that claims
    // what the stack asks for is a candidate like any other. A record that is there and
    // cannot be read refuses the listing, for the reason it refuses a diagnosis: an
    // answer that quietly left a stranger's service out would settle a contest nobody
    // was told about.
    let installed = crate::app::plugins::read(ctx)?;
    let wired = super::settle(
        &manifest,
        installed.installed(),
        &crate::app::targets::chosen_fillers(ctx),
    );
    Ok(WiringReport {
        unfilled: super::unfilled(&wired),
        wired,
    })
}

/// The parts a choice's offer is named over, in the order it is built, as a refusal
/// names them.
///
/// The choice itself is one of them: an answer carried over to a different service or
/// capability is not an answer to this reading, however much else it shares.
const OFFERED: [&str; 6] = [
    "the choice itself",
    "what fills it now",
    "what asks for it",
    "what it would leave unfilled",
    "where the household would watch and sign in",
    "what it stops and starts",
];

/// Choose which service fills a capability, and say what that costs.
///
/// Answered with no agreement, it is the reading: the whole change worked out, with
/// the name it goes by, and nothing written. Answered with that name, the reading is
/// worked out again from the wiring as it stands and the change is made only where
/// the two agree. A rehearsal checks the name the same way and writes nothing either.
///
/// # Errors
///
/// Returns the [`Problem`] for a reason that cannot be recorded, a stack that cannot be
/// read, a service this stack does not have, one that cannot do the thing, a capability
/// nothing asks for, one the named service already fills, an agreement naming a
/// reading that has since moved, or a settings file that could not be written.
async fn substituting(
    ctx: &Ctx,
    filling: &crate::app::Filling,
) -> Result<SubstitutionReport, Box<Problem>> {
    let reason = filling.reason.as_deref().filter(|said| !said.is_empty());
    if let Some(said) = reason {
        reasonable(said)?;
    }
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;

    let held = crate::app::targets::chosen_fillers(ctx);
    let installed = crate::app::plugins::read(ctx)?;
    let mut substitution = super::substitute(
        &manifest,
        installed.installed(),
        &held,
        &filling.capability,
        &filling.service,
    )
    .map_err(|refused| Box::new(problem(ctx, &refused, (&manifest, installed.installed()))))?;
    substitution.why = reason.map(str::to_owned);

    let unvetted = crate::overlay::unvetted(ctx);
    let chosen = held.recorded(&substitution.setting);
    let (lapsing, ending) = crate::app::plugins::granting::ending(
        ctx,
        &manifest,
        (installed.installed(), installed.installed()),
        (&held, &chosen),
    );
    let signing_in = signing_in(ctx, &manifest, &installed, (&filling.capability, &chosen));
    let standing = offer(&substitution, signing_in.as_deref());
    let created_again = crate::app::project::loose(ctx, &substitution.starts, &[]).await;
    let reading = |applied, unran, guards: Vec<crate::update::run::Moved>| SubstitutionReport {
        rehearsed: false,
        substitution: substitution.clone(),
        applied,
        agreement: standing.clone(),
        unvetted: unvetted.clone(),
        created_again: created_again.clone(),
        unran,
        unsettled: crate::seed::run::left(Vec::new(), guards.iter()),
        watched: crate::seed::run::lost(None, guards.iter()),
        guards,
        ended: ending.clone(),
        noted: crate::automations::renderer_unkeyed(ctx, &filling.capability, &filling.service)
            .into_iter()
            .collect(),
        signing_in: signing_in.clone(),
    };
    let Some(answered) = filling.agreement.as_deref() else {
        return Ok(reading(false, Vec::new(), rehearsed(ctx, &manifest).await));
    };
    let moved = crate::agreement::differs(answered, &standing, &OFFERED);
    if !moved.is_empty() {
        return Err(Box::new(offer_moved(
            &filling.capability,
            &moved,
            &standing,
        )));
    }
    let resolved = crate::settings::Resolved::of(ctx, Some(&manifest), installed.installed());
    let overwrites = writing::regenerated(ctx, &manifest, &installed, &chosen, &resolved)?;
    if ctx.dry_run {
        return Ok(reading(false, Vec::new(), rehearsed(ctx, &manifest).await));
    }

    // The record of the change goes down before the change does, so a run stopped
    // between the two leaves a journal entry for a setting that still holds its old
    // value — which unwinds to the value it already has. The other order leaves a
    // changed setting nothing can put back.
    let (Some(path), Some(paths), Some(stack)) = (
        ctx.settings.env_file.as_deref(),
        crate::app::targets::layout(ctx),
        crate::app::project::directory(ctx),
    ) else {
        return Err(Box::new(nowhere_to_record()));
    };
    let overwrites =
        writing::networked(ctx, &manifest, &installed, &chosen, resolved, overwrites).await?;
    let stamp = ctx.stamp();
    let (mut changes, writes) = changed(&substitution, &held, (&filling.capability, reason), stamp);
    writing::unmoved(&overwrites, writing::WIRING)?;
    changes.extend(
        overwrites
            .iter()
            .map(|overwrite| overwrite.journalled(super::OPERATION, stamp)),
    );
    crate::app::recover::journalled(&paths.journal(), &changes)
        .map_err(|failure| Box::new(failure.problem()))?;
    let taken = key_taken_back(ctx, &substitution)?;
    settled_on(
        ctx,
        &manifest,
        (installed, &lapsing, stamp),
        (path, writes, &overwrites),
    )
    .await
    .map_err(|refused| taken.refusing(ctx, refused))?;

    let unran = carried_out(ctx, &stack, &substitution).await;
    Ok(reading(true, unran, taken_alone(ctx, &manifest).await))
}

/// Every setting of `writes` written to `path`, the project written over with `overwrites`, and
/// each grant `lapsing` from what is `installed` ended at `stamp`.
///
/// # Errors
///
/// At the first of them that could not be written.
async fn settled_on(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    (mut installed, lapsing, stamp): (
        crate::plugin::Register,
        &[(String, crate::plugin::Grant)],
        crate::instant::Instant,
    ),
    (path, writes, overwrites): (
        &std::path::Path,
        Vec<(&'static str, String)>,
        &[writing::Overwrite],
    ),
) -> Result<(), Box<Problem>> {
    for (key, value) in writes {
        kept(path, key, &value)?;
    }
    writing::overwritten(ctx, overwrites, writing::WIRING)?;
    crate::app::plugins::granting::ended(ctx, &mut installed, lapsing, stamp).await?;
    crate::app::project::secrets_written(ctx, manifest, installed.installed())
        .as_ref()
        .map_err(crate::app::plugins::diagnosed)?;
    Ok(())
}

/// Take back the key the core minted for the metrics renderer `substitution` stops, where it
/// changes which one draws: before the choice is written, so one that ends part of the way
/// leaves no key to what it stops.
///
/// # Errors
///
/// Where the record of that key cannot be read or written.
fn key_taken_back(
    ctx: &Ctx,
    substitution: &crate::wiring::Substitution,
) -> Result<crate::automations::Taken, Box<Problem>> {
    if substitution.capability != RENDERS {
        return Ok(crate::automations::Taken::default());
    }
    let stopped: Vec<&str> = substitution.stops.iter().map(String::as_str).collect();
    crate::automations::renderer_key_taken_back(ctx, &stopped)
        .map_err(|failure| Box::new(failure.problem()))
}

/// What `chosen`, a choice for `capability`, would mean for who signs in and who can be
/// invited, where it leaves the household watching from a media server that holds none of the
/// accounts lemonfiber makes; nothing where the choice is of neither.
fn signing_in(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &crate::plugin::Register,
    (capability, chosen): (&str, &super::Chosen),
) -> Option<String> {
    if ![serve::CAPABILITY, source::CAPABILITY].contains(&capability) {
        return None;
    }
    let fillers = super::Fillers::of(manifest, installed.installed(), chosen, None);
    crate::app::invite::itself::here(ctx, manifest, &fillers)
        .map(|apart| format!("{}.", apart.chosen()))
}

/// What `substitution` moves, moved in the project in `stack`: each part it stops with its
/// fence, each it starts, and every service still running brought up on the project it
/// wrote; each that could not be is answered.
async fn carried_out(
    ctx: &Ctx,
    stack: &std::path::Path,
    substitution: &crate::wiring::Substitution,
) -> Vec<crate::model::Unran> {
    let running = crate::settings::restarting::listed(ctx).await;
    let stopped = stopping(substitution, &running);
    let mut unran = parts_ran(ctx, stack, &stopped, &substitution.starts).await;
    let started: Vec<String> = substitution
        .starts
        .iter()
        .filter(|part| !unran.iter().any(|one| one.service == **part))
        .cloned()
        .collect();
    unran.extend(rejoined(ctx, &running, &stopped, &started).await);
    unran
}

/// Each part `substitution` stops, followed by its fence where one of `running` holds it.
fn stopping(substitution: &crate::wiring::Substitution, running: &[String]) -> Vec<String> {
    substitution
        .stops
        .iter()
        .flat_map(|part| {
            let fence = format!("{part}{}", crate::fence::SUFFIX);
            std::iter::once(part.clone()).chain(running.contains(&fence).then_some(fence))
        })
        .collect()
}

/// Each of `stops` stopped and each of `starts` started, run in the project in `stack`,
/// answering each one that could not be.
async fn parts_ran(
    ctx: &Ctx,
    stack: &std::path::Path,
    stops: &[String],
    starts: &[String],
) -> Vec<crate::model::Unran> {
    let mut unran = Vec::new();
    let parts = stops
        .iter()
        .map(|part| (part, false))
        .chain(starts.iter().map(|part| (part, true)));
    for (part, running) in parts {
        if let Err(because) = crate::app::engine::ran(ctx, stack, part, running).await {
            unran.push(crate::model::Unran {
                service: part.clone(),
                because,
            });
        }
    }
    unran
}

/// Each of `running` but `stopped` brought up on the project the change wrote, so the
/// engine recreates each whose entry or networks it moved: an asker joins the network
/// it shares with the part that fills its ask now. Each of those and of `started` is
/// waited on until it is healthy and answers, and each that is not is named with why.
async fn rejoined(
    ctx: &Ctx,
    running: &[String],
    stopped: &[String],
    started: &[String],
) -> Vec<crate::model::Unran> {
    let kept: Vec<String> = running
        .iter()
        .filter(|service| !stopped.contains(service))
        .cloned()
        .collect();
    match crate::settings::restarting::brought_up(ctx, &kept, started).await {
        Ok(()) => Vec::new(),
        Err(Unrestarted::Unrisen(unran)) => unran,
        Err(Unrestarted::Refused(because)) => kept
            .into_iter()
            .map(|service| crate::model::Unran {
                service,
                because: because.clone(),
            })
            .collect(),
    }
}

/// Every change choosing `substitution` over `held` journals at `stamp`, and each setting it
/// writes with its value. The reasons are written only where they change, so a choice made
/// with nothing said, over choices that had nothing said either, leaves no trace of a
/// setting that holds nothing.
fn changed(
    substitution: &crate::wiring::Substitution,
    held: &crate::wiring::Chosen,
    (capability, reason): (&str, Option<&str>),
    stamp: crate::instant::Instant,
) -> (Vec<crate::journal::Change>, Vec<(&'static str, String)>) {
    let reasons = substitution
        .along
        .iter()
        .fold(held.clone(), |held, one| held.unsaid(&one.capability))
        .reasons_with(capability, reason);
    let before = held.reasons();
    let mut changes = super::parted(substitution, stamp);
    changes.push(super::recorded(
        substitution,
        held.setting().as_deref(),
        stamp,
    ));
    let mut writes = vec![(super::FILLS_KEY, substitution.setting.clone())];
    if reasons != before {
        changes.push(super::recorded_why(
            substitution,
            before.as_deref(),
            reasons.as_deref(),
            stamp,
        ));
        writes.push((super::FILLS_WHY_KEY, reasons.unwrap_or_default()));
    }
    (changes, writes)
}

/// One setting written, or the settings file's own refusal.
fn kept(path: &std::path::Path, key: &str, value: &str) -> Result<(), Box<Problem>> {
    crate::config::store::set(path, key, value).map_err(|err| Box::new(err.problem()))
}

/// What a reading of a choice names itself, part by part, `signing_in` what it says of a
/// household it leaves watching from one server with its accounts in another.
fn offer(substitution: &crate::wiring::Substitution, signing_in: Option<&str>) -> String {
    let choice = [substitution.capability.as_str(), substitution.now.as_str()];
    let was = [substitution.was.as_deref().unwrap_or_default()];
    let asked: Vec<&str> = substitution.asked_by.iter().map(String::as_str).collect();
    let left: Vec<String> = substitution
        .leaves_unfilled
        .iter()
        .map(ToString::to_string)
        .collect();
    let left: Vec<&str> = left.iter().map(String::as_str).collect();
    let along = substitution.along.iter().flat_map(|one| {
        [
            one.capability.as_str(),
            one.was.as_deref().unwrap_or_default(),
        ]
    });
    let signing: Vec<&str> = along.chain(signing_in).collect();
    let stops = substitution
        .stops
        .iter()
        .map(|part| ["stops", part.as_str()]);
    let starts = substitution
        .starts
        .iter()
        .map(|part| ["starts", part.as_str()]);
    let moving: Vec<&str> = stops.chain(starts).flatten().collect();
    crate::agreement::parted(&[&choice, &was, &asked, &left, &signing, &moving])
}

/// A reason that can be recorded beside a choice: one line of printable text, and no
/// longer than a reason may be.
///
/// A control character is refused with the line breaks, because the reason is printed
/// back to a terminal, and one that carried an escape sequence would be rewriting the
/// screen it is shown on.
fn reasonable(said: &str) -> Result<(), Box<Problem>> {
    let long = said.chars().count() > crate::wiring::REASON_MOST;
    if long || said.chars().any(char::is_control) {
        return Err(Box::new(unreasonable(long)));
    }
    Ok(())
}

/// A refusal in the form an operator can act on.
///
/// Each is a different mistake with a different next step, so each gets
/// its own code and its own remedy rather than one "that did not work".
fn problem(
    ctx: &Ctx,
    refused: &Refused,
    (manifest, installed): (&lemonfiber_manifest::Manifest, &[crate::plugin::Installed]),
) -> Problem {
    let listing = Remedy::new("See what this stack wires to what").with_detail("lemonfiber wiring");
    match refused {
        Refused::NoSuchService(service) => Problem::new(
            NO_SUCH_FILLER,
            format!("there is no service called {service} in this stack"),
            "Nothing was changed. A capability is filled by a service this stack \
             declares, and that name is not one of them.",
            Remedy::new("List the services this stack has").with_detail("lemonfiber catalogue"),
        )
        .or_try(listing),
        Refused::DoesNotProvide {
            service,
            capability,
        } => Problem::new(
            CANNOT_FILL,
            format!("{service} does not provide {capability}"),
            "Nothing was changed. Filling a capability with a service that does not \
             declare it would point everything that asked at something that cannot \
             answer.",
            Remedy::new("See which services declare it")
                .with_detail("lemonfiber plugin capabilities"),
        )
        .or_try(listing),
        Refused::NothingAsks(capability) => unasked::problem(ctx, manifest, installed, capability),
        Refused::AlreadyFills {
            service,
            capability,
        } => Problem::new(
            ALREADY_FILLS,
            format!("{service} already fills {capability}"),
            "Nothing was changed, and nothing needed to be.",
            listing,
        )
        .in_state(crate::error::State::Guided),
        Refused::VpnDeclined(capability) => Problem::new(
            VPN_DECLINED,
            "torrents run without a VPN; turn the VPN on first",
            format!(
                "Nothing was changed. {} records that torrents run without a VPN, so \
                 nothing fills {capability} whatever is chosen.",
                crate::config::VPN_KEY
            ),
            Remedy::new("Turn the VPN on, then choose what fills it").with_detail(format!(
                "lemonfiber config set {} on",
                crate::config::VPN_KEY
            )),
        ),
        Refused::SharesMedia { .. } => Problem::new(
            MEDIA_SHARED,
            refused.to_string(),
            "Nothing was changed. A curator chosen stands in for each other curator filing \
             only media it files: taking this one out would leave the media only it files \
             with nothing filing them, and keeping it would leave two curators on one root \
             folder.",
            Remedy::new("Choose a curator that files every media type the other one files")
                .with_detail("lemonfiber wiring"),
        ),
        Refused::LeavesUnserved {
            service,
            filler,
            media,
        } => unserved::problem(ctx, (manifest, installed), (service, filler), media),
    }
}

/// There is nowhere to record the choice, so the choice cannot be made.
fn nowhere_to_record() -> Problem {
    Problem::new(
        CHOICE_UNWRITABLE,
        "there is no settings file to record the choice in",
        "Nothing was changed. Which service fills a capability is a setting, and \
         this run has no settings file to put it in.",
        Remedy::new("Set this machine up first").with_detail("lemonfiber setup"),
    )
}

/// A choice answering a reading of the wiring that has since moved.
///
/// Every part that moved is named, because an operator told only that something
/// changed has to read the whole choice again to find out what.
fn offer_moved(capability: &str, moved: &[&str], standing: &str) -> Problem {
    Problem::new(
        WIRING_MOVED,
        format!("That choice was agreed to against a different reading of {capability}"),
        format!(
            "Since it was read, {} changed, so nothing was changed. Agreeing to it now \
             would be agreeing to something nobody saw.",
            moved.join(" and ")
        ),
        Remedy::new("Read the choice again, and answer the name it prints")
            .with_detail(format!("the offer standing now is {standing}")),
    )
    .in_state(crate::error::State::Guided)
}

/// A reason that cannot be recorded beside a choice.
fn unreasonable(long: bool) -> Problem {
    let why = if long {
        format!(
            "A reason is read on one line beside the choice it explains, and may be at most \
             {} characters.",
            crate::wiring::REASON_MOST
        )
    } else {
        "A reason is read on one line beside the choice it explains, so it may hold no \
         line break or other control character."
            .to_owned()
    };
    Problem::new(
        UNREASONABLE,
        "That reason cannot be recorded with the choice",
        format!("{why} Nothing was changed."),
        Remedy::new("Say why in one shorter line, or make the choice with no reason"),
    )
}

#[cfg(test)]
mod tests;
