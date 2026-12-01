//! Which of the core's own commands each name reaches.
//!
//! The whole of this surface's authority. A command is what the command line
//! produces too, so an action reaching a command cannot be something only a browser
//! can do — and a name outside the table is refused rather than invented, which is
//! what keeps the two surfaces the same size.
//!
//! Only the actions that *change* something are here. Asking what the stack is
//! doing is a read and has an endpoint of its own; a write that also happens to
//! report is still a write — and so is one that mostly waits. A guard exists to
//! stop the services when the drive under them goes, and a walk searches, grabs
//! and imports; that both spend most of their time watching does not make either
//! of them a question.
//!
//! Two of them answer with what a read answers and are here for the same reason.
//! Widened to the checks that disturb a running system, a diagnosis takes the tunnel
//! away to prove it comes back and spends a real search against the indexers; widened
//! to asking the indexers what they carry, a trace spends one too. So both are asked
//! for at the door changes are asked for, whatever their answers look like. A read
//! that disturbed something would not be a read.

use lemonfiber_core::app::restore::Kept;
use lemonfiber_core::app::support::Destination;
use lemonfiber_core::app::{
    Command, Diagnosing, Gathering, Hostable, InstallsAgreed, Keeping, LettingGo, Removing,
    Restarting, Restoring, Waiting, HOSTABLE,
};
use lemonfiber_core::bundle::run::{Wanted, LINES};
use lemonfiber_core::companion::Asked as Paired;
use lemonfiber_core::doctor::Narrowing;
use lemonfiber_core::uninstall::{Tier, TIERS};
use lemonfiber_core::update::run::Asked;
use lemonfiber_error::codes::{life, rate, update};
use lemonfiber_error::Code;

mod choosing;
mod extending;
mod household;
mod migrating;
mod notifying;
mod settling;
mod sharing;
mod viewing;
mod wishing;

use super::asked::{unwanted, Arguments, Disturbing};
use super::reading::{consent, diagnosing, following, listing, spacing, widening};
use super::Refused;

/// Every action this surface offers, in the order they are worth reading.
///
/// Held as a list so what the surface offers can be counted and checked against what
/// it translates, rather than knowable only one match arm at a time.
pub const OFFERED: &[&str] = &[
    "up",
    "down",
    "switch",
    "restart",
    "pull",
    "config-set",
    "quality-set",
    "quality-reapply",
    "quality-upgrade",
    "seed",
    "adopt",
    "migrate-adopt",
    "migrate-beside",
    "migrate-replace",
    "migrate-import",
    "reset",
    "forget",
    "uninstall",
    "space",
    "stop-seeding",
    "bandwidth",
    "downloads-pause",
    "downloads-resume",
    "update",
    "backup",
    "invite",
    "remove",
    "reissue",
    // An action rather than a read, because it is made rather than read: the first one
    // mints the stack's identifier, and material that expires is not for a cache.
    "companion-pair",
    "household-allow",
    "household-approve",
    "household-decline",
    "household-handoff",
    "grant",
    "watched",
    "tune",
    "play",
    "ask",
    "notify-choose",
    "push-woken",
    "support",
    "restore",
    "watch",
    "hosting-install",
    "hosting-remove",
    "run",
    "walkthrough",
    "diagnose",
    "repair",
    "undo",
    "accept",
    "search",
    "wiring-fill",
    "plugin-install",
    "plugin-update",
    "plugin-remove",
    "plugin-prove",
    "plugin-run",
    "credentials-revoke",
    "internal-certificate-replace",
    "settings-set",
    "settings-clear",
];

/// One action a key may call, as the contract publishes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByAKey {
    /// The action, by the name every surface calls it.
    pub action: &'static str,
    /// Whether calling it disturbs the running system: services restart, or the tunnel
    /// is taken away to prove it comes back.
    pub disturbs: bool,
    /// Whether calling it again with the same arguments leaves the stack as calling it
    /// once did.
    ///
    /// Read by where the stack ends up, not by whether the work is done again: a second
    /// restart takes the services down a second time and leaves them running, as the
    /// first did. False where a second call can leave the stack somewhere the first did
    /// not: an update moves to whatever is newest by then, and a disturbing diagnosis
    /// takes the tunnel away each time to prove it comes back, so whether it does is the
    /// outcome of every call rather than of the first.
    pub idempotent: bool,
    /// The code a call carrying back an offer that has moved is refused with, where its
    /// rehearsal answers one; none where it answers no offer.
    pub moved: Option<Code>,
}

/// Every action a key may call, in the order they are worth reading.
///
/// Short on purpose, and every entry is something that can be undone or that widens
/// nothing the stack trusts. Held to [`crate::entitled::callable_by_a_key`], which is
/// what actually decides, by a test in both directions: a name here a key could not
/// call, or a command a key can call that no name here reaches, is red.
pub const KEY_CALLABLE: &[ByAKey] = &[
    ByAKey {
        action: "restart",
        disturbs: true,
        idempotent: true,
        moved: Some(life::RESTART_MOVED),
    },
    ByAKey {
        action: "diagnose",
        disturbs: true,
        idempotent: false,
        moved: None,
    },
    ByAKey {
        action: "update",
        disturbs: true,
        idempotent: false,
        moved: Some(update::UPDATE_MOVED),
    },
    ByAKey {
        action: "downloads-pause",
        disturbs: false,
        idempotent: true,
        moved: Some(rate::PAUSING_MOVED),
    },
    ByAKey {
        action: "downloads-resume",
        disturbs: false,
        idempotent: true,
        moved: Some(rate::PAUSING_MOVED),
    },
];

/// The actions that must be told what to act on.
///
/// A guard is one of them for a reason the other three do not share: it is not
/// that the request has lost its subject, but that a watch with nothing to stop
/// would see the drive vanish and have nothing to do about it. The command line
/// refuses all four the same way.
const NAMES_ITS_FORMS: [&str; 4] = ["switch", "restart", "pull", "watch"];

/// Which completed download to stop seeding, and the offer being answered.
///
/// Named apart for the same reason, and it is the one where the subject matters most:
/// this is the only request on this surface that destroys something outside the
/// machine's own filesystem, and one naming no download has lost the thing that makes
/// it safe. It takes no `confirm` — the yes is the offer's own name, so the only way
/// to reach the removal is through the run that said what it costs.
fn stopping(download: Option<String>, offer: Option<String>) -> Result<Command, Refused> {
    let download = download.ok_or_else(|| missing("stop-seeding", "download"))?;
    Ok(Command::StopSeeding(LettingGo {
        download,
        agreement: offer,
    }))
}

/// The command a warning being answered names, or why it names none.
///
/// Over the whole suite. Only something a run warns about can be answered, and a
/// narrowed run is a run that may not have raised it — so what a browser narrows is
/// the diagnosis it reads, not the warning it answers.
///
/// Apart from the table for the reason [`about_a_person`] is: the table is one row per
/// request, and an action that has to say what it lacks before it can name a command
/// is longer than a row.
fn accepting(check: Option<String>, disruptive: Disturbing) -> Result<Command, Refused> {
    let Some(check) = check else {
        return Err(missing("accept", "check"));
    };
    Ok(Command::Doctor(Diagnosing {
        narrowing: Narrowing::Suite,
        disruptive: disruptive.included(),
        accept: Some(check),
    }))
}

/// Restoring one archive, named the way the server can name one, under the consent
/// this run was given.
fn restoring(
    name: String,
    repoint: bool,
    consent: lemonfiber_core::app::restore::Consent,
) -> Command {
    Command::Restore(Restoring {
        archive: Kept::Named(name),
        repoint,
        consent,
    })
}

/// The command an action names, or why it names none.
///
/// # Errors
///
/// Returns the [`Refused`] a caller should be answered with.
pub fn named(action: &str, given: Arguments) -> Result<Command, Refused> {
    if let Some(refused) = beforehand(action, &given) {
        return Err(refused);
    }
    carried(action, given)
}

/// The command an action's arguments come to, once nothing they carry is refused.
///
/// Apart from [`named`] so that what each action reads off the carrier can be asked
/// with nothing in the way — which is how an argument an action reads and the table
/// refuses it is found, rather than by somebody asking for it over the web.
pub(crate) fn carried(action: &str, given: Arguments) -> Result<Command, Refused> {
    // Everything addressed to somebody who lives here goes next door before this takes
    // the carrier apart: each has to say what it lacks before it can name a command,
    // which is longer than a row, and none of the fields they use is one this reads.
    if household::about_the_household(action) {
        return household::asked_for(action, given);
    }
    // Apart for the same reason: seven fields no other row reads, and nothing here to
    // refuse — what a share or a window means is the core's answer for every surface.
    if sharing::about_the_line(action) {
        return Ok(sharing::asked_for(action, given));
    }
    // And again, four times: one field and nothing to refuse, two fields and one
    // refusal, and a plugin, a capability's filler or a setting with a missing subject
    // the only thing to refuse.
    if migrating::about_a_setup_already_here(action) {
        return Ok(migrating::asked_for(action, &given));
    }
    if choosing::about_the_quality(action) {
        return choosing::asked_for(action, &given);
    }
    if extending::about_extending(action) {
        return extending::asked_for(action, given);
    }
    if settling::about_settings(action) {
        return settling::asked_for(action, given);
    }
    let Arguments {
        forms,
        services,
        wait,
        service,
        archive,
        at,
        repoint,
        write,
        logs,
        filenames,
        reveal,
        only,
        check,
        disruptive,
        offer,
        agreed,
        approved,
        confirm,
        now,
        item,
        term,
        season,
        download,
        kept,
        tier,
        ..
    } = given;
    match action {
        // Starting named services and bringing a form up are different requests
        // rather than one request with an argument, exactly as stopping them and
        // tearing a form down are, and Compose spells both pairs differently.
        "up" if services.is_empty() => starting(action, forms, (offer, approved)),
        "up" => Ok(Command::Start { forms, services }),
        "down" => Ok(Command::stopping(forms, services, wait)),
        "switch" => starting(action, forms, (offer, approved)),
        "restart" => Ok(Command::Restart(Restarting {
            forms,
            services,
            offer,
        })),
        "pull" => Ok(Command::Pull { forms }),
        "seed" => Ok(Command::Seed),
        "adopt" => Ok(Command::Adopt),
        "reset" => Ok(Command::Reset {
            agreement: filled(offer),
        }),
        // Unconfirmed it lists what would go, which is the same listing `/api/stored`
        // answers with — so what a browser agrees to is what it was shown.
        "forget" => Ok(Command::Forget { confirm }),
        // The same reading twice, over the operator's own disk: unconfirmed it is the
        // account `/api/space` answers with, and confirmed it takes only what that
        // account named as costing nothing.
        "space" => spacing(offer, only),
        // The one thing that account names and leaves alone, asked for on its own.
        "stop-seeding" => stopping(download, offer),
        // Unconfirmed it is the listing `/api/uninstall` answers with, so what a
        // browser agrees to is what it was shown. Which removal is required: one
        // with none named has lost the only part of it that decides what goes.
        "uninstall" => removing(tier, confirm, offer, wait),
        "update" => Ok(updating(service, confirm, wait, (offer.clone(), approved))),
        "backup" => Ok(Command::Backup { service }),
        // The two reads this surface serves twice, each reaching the same command its
        // own endpoint reaches and widened by the same word the command line widens
        // it with. Neither is a second reading of the stack; each is the reading that
        // changes it — the tunnel taken away to prove the killswitch, and a live
        // search spent against the indexers. A read that disturbed something would
        // not be a read, and a POST is the only door this surface has that is not one.
        "diagnose" => widening(action, disruptive.included()).and_then(|()| diagnosing(only)),
        "search" => widening(action, disruptive.allowed()).and_then(|()| following(term, season)),
        // The offer and the yes are one action because they are one request read
        // twice: unconfirmed it says what each repair would do and what else
        // changes if it does, and confirmed it carries out what was agreed to.
        "repair" => consent(confirm, offer, agreed).map(|consent| Command::Repair {
            consent,
            disruptive: disruptive.included(),
        }),
        // The stamp, or nothing. Naming one asks for that run back; naming none asks
        // for the last repair, which is what this action meant before a run could be
        // named and what the dashboard's errand still sends. What reversing a run takes
        // and which of its changes need a service to reach stay the core's to decide.
        "undo" => Ok(Command::Undo { run: at }),
        "accept" => accepting(check, disruptive),
        // The bundle goes where lemonfiber keeps its own files. A browser has no
        // filesystem in front of it and no path it could name that would mean
        // anything here, so the destination is settled rather than asked for —
        // which answers *which path*, the only web-specific question a bundle has.
        "support" => Ok(Command::Support(Gathering {
            write,
            wanted: Wanted::asked(logs.unwrap_or(LINES), filenames, reveal, confirm),
            dest: Destination::Kept,
        })),
        // By the name it was written under, never by a path. The server runs as the
        // operator, so a path it accepted would be a path it could read; a name is
        // resolved beneath the backups directory by the core and nowhere else.
        "restore" => match archive {
            Some(name) => listing(confirm, offer).map(|consent| restoring(name, repoint, consent)),
            None => Err(missing(action, "archive")),
        },
        "watch" => Ok(Command::Watch { forms }),
        "companion-pair" => Ok(Command::Companion(Paired::Pair)),
        // Which one is required of both halves, and a word naming none of them is
        // refused by name rather than taken for whichever came first in the list.
        "hosting-install" => {
            keeping(action, kept).map(|what| Command::Hosting(Keeping::Install { what, forms }))
        }
        "hosting-remove" => {
            keeping(action, kept).map(|what| Command::Hosting(Keeping::Remove { what }))
        }
        "run" => running(service, now.at_once()),
        // Naming nothing is a request rather than an omission: a walk asked for
        // nothing in particular suggests something likely to work, which is what an
        // operator with an empty library needs. Blank is nothing named, not an
        // empty title, so a browser that sent the field and left it alone asks the
        // same thing as one that left it out.
        "walkthrough" => Ok(Command::Walkthrough { item: filled(item) }),
        _ => Err(unknown(action)),
    }
}

/// What was written, where anything was: a field sent and left blank names nothing,
/// so it reads as one left out.
fn filled(written: Option<String>) -> Option<String> {
    written.filter(|given| !given.trim().is_empty())
}

/// A name this surface does not offer, refused as itself rather than invented.
fn unknown(action: &str) -> Refused {
    Refused::Unknown {
        name: action.to_owned(),
    }
}

/// Which of the four removals was asked for, and what was answered about it.
///
/// The removal is required: one with none named has lost the only part of it that
/// decides what goes, and defaulting it would mean a request that lost a word in
/// transit removing something nobody asked about. A word that names none of the four
/// is refused by name, with the four listed — for the reason a hostable is.
///
/// Nothing typed is nothing agreed to, which is why an empty name is dropped rather
/// than carried: a listing answered with an empty name is an answer to no listing.
fn removing(
    tier: Option<String>,
    confirm: bool,
    offer: Option<String>,
    wait: Waiting,
) -> Result<Command, Refused> {
    let Some(named) = tier else {
        return Err(missing("uninstall", "tier"));
    };
    let chosen = Tier::named(&named).ok_or_else(|| Refused::Unrecognised {
        argument: named,
        offered: TIERS
            .iter()
            .map(|tier| tier.name())
            .collect::<Vec<_>>()
            .join(", "),
    })?;
    Ok(Command::Uninstall(
        Removing::surveying(chosen)
            .confirmed(confirm)
            .agreeing(filled(offer))
            .waiting(wait),
    ))
}

/// What moving the stack onto this build's pinned versions was asked for.
///
/// One request read twice: unconfirmed it says what would change and touches nothing,
/// and confirmed it takes those steps behind a backup — so what a browser agrees to is
/// what it was shown.
///
/// Apart from the table for the reason [`removing`] is: what it builds is longer than
/// a row. Nothing here can refuse, because a service the stack does not declare is the
/// core's answer rather than this surface's.
fn updating(
    service: Option<String>,
    confirm: bool,
    wait: Waiting,
    (offer, approved): (Option<String>, Vec<String>),
) -> Command {
    Command::Update(Asked {
        service,
        confirm,
        wait,
        offer,
        approved,
    })
}

/// The run-and-exit service a run names, run at once where `now`, or why it names none.
fn running(service: Option<String>, now: bool) -> Result<Command, Refused> {
    service
        .map(|service| Command::Run { service, now })
        .ok_or_else(|| missing("run", "service"))
}

/// A start of whole forms, `up` or `switch` as `action` names it, carrying the yes to the
/// installs it offers.
fn starting(
    action: &str,
    forms: Vec<String>,
    (offer, approved): (Option<String>, Vec<String>),
) -> Result<Command, Refused> {
    let offer = installing(action, offer, approved)?;
    Ok(if action == "switch" {
        Command::Switch { forms, offer }
    } else {
        Command::Up { forms, offer }
    })
}

/// The yes a start carries to the installs it offers: the offer and every approval given
/// apart from it, nothing where it carries neither, and refused where it carries approvals
/// with no offer for them to stand beside.
fn installing(
    action: &str,
    offer: Option<String>,
    approved: Vec<String>,
) -> Result<Option<InstallsAgreed>, Refused> {
    match offer {
        Some(offer) => Ok(Some(InstallsAgreed { offer, approved })),
        None if approved.is_empty() => Ok(None),
        None => Err(missing(action, "offer")),
    }
}

/// The refusal of `action` for lacking `argument`.
fn missing(action: &str, argument: &str) -> Refused {
    Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    }
}

/// Which long-running command was named, or why the word names none: it can refuse, so it
/// sits beside its refusal rather than in the table, and what it offers is built from the
/// list itself, so a command that becomes hostable is offered without anybody saying so.
fn keeping(action: &str, kept: Option<String>) -> Result<Hostable, Refused> {
    let Some(named) = kept else {
        return Err(missing(action, "kept"));
    };
    Hostable::named(&named).ok_or_else(|| Refused::Unrecognised {
        argument: named,
        offered: HOSTABLE
            .iter()
            .map(|one| one.name())
            .collect::<Vec<_>>()
            .join(", "),
    })
}

/// Why a request is refused before the command it names is looked for.
///
/// The three refusals that are about the request as a whole rather than about
/// something one action needs: a subject that cannot be left out, an argument the
/// action's command has nowhere to put, and a pair that names two requests at once.
/// None of them depends on which command is reached, so all three are settled
/// before anything looks.
fn beforehand(action: &str, given: &Arguments) -> Option<Refused> {
    // Naming nothing means everything for the actions that can mean it, and is a
    // mistake for the four that cannot: switching to nothing, restarting nothing,
    // fetching nothing and guarding nothing are each a request with nothing to act
    // on, and the command line refuses all four the same way.
    if NAMES_ITS_FORMS.contains(&action) && given.forms.is_empty() {
        return Some(missing(action, "forms"));
    }
    if let Some(refused) = unwanted(action, given, OFFERED) {
        return Some(refused);
    }
    if let Some(refused) = viewing::alongside(action, given) {
        return Some(refused);
    }
    (action == "up" && given.offer.is_some() && !given.services.is_empty()).then(|| {
        Refused::Together {
            action: action.to_owned(),
            argument: "offer".to_owned(),
            alongside: "services".to_owned(),
        }
    })
}

#[cfg(test)]
mod tests;
