//! What a run leaves with.
//!
//! An exit code is the only thing a script reads, so deciding one is its own
//! concern rather than a tail on whatever produced the outcome. Every code this
//! binary can return is named here, beside the reasoning for it — a script can
//! branch on *why* something failed rather than merely on whether it did.

use std::process::ExitCode;

mod reporting;

// What each report's own answer comes to. Its own file because that is a different
// question from the one this file asks: here is which code a problem or an outcome
// deserves, there is what one report says about itself.
mod reports;

pub(crate) use reporting::{complain, no_config_home, reported};

use reports::{
    accounting, adopting, carrying, forgetting, installing, letting_go, lifecycle, moving, pausing,
    removing, removing_it, replacing, rotating, setting_up, sharing, standing,
};
pub(crate) use reports::{repairing, reset_exit, seed_exit, unshown, upgrade_exit};

use lemonfiber_core::app::Outcome;
use lemonfiber_core::doctor::Overall;
use lemonfiber_core::model::{
    Disposition, HandoffState, MetricsState, MusicReport, Triggered, WiringReport,
};
use lemonfiber_error::codes::{leaves, Leaves};
use lemonfiber_error::Problem;

/// A general failure. Codes are meaningful so a script can branch on *why*
/// something failed rather than merely on whether it did.
pub(crate) const FAILURE: u8 = Leaves::Failure.exit();

/// A flag or argument the operator gave could not be understood.
pub(crate) const USAGE: u8 = 2;

/// Something outside lemonfiber has to be fixed before it can act.
pub(crate) const PREFLIGHT: u8 = Leaves::Preflight.exit();

/// Something the operator wrote was refused.
pub(crate) const VALIDATION: u8 = Leaves::Validation.exit();

/// Which exit code a problem deserves.
///
/// A script branching on failure needs to know whether to fix its own input,
/// start Docker, or wait longer, and one code for all three tells it nothing.
/// Which of those a code means is declared beside the code, in the registry.
pub(crate) fn exit_code(problem: &Problem) -> u8 {
    leaves(problem.code).exit()
}

/// A restore that only listed what it would put back is waiting on an agreement; one that
/// put something back succeeded, but where the media server stays stopped since whoever left the
/// household could not be kept out; and a reading of the copy running arrived.
fn copied(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::Restore(report) => match &report.done {
            None => ExitCode::from(VALIDATION),
            Some(done) if done.household.household_shut.is_some() => ExitCode::from(FAILURE),
            Some(_) => ExitCode::SUCCESS,
        },
        _ => ExitCode::SUCCESS,
    }
}

/// A cross-seed or announce command whose pass, reload or replay went unasked or undecided
/// failed; any other answer, and a reading of the automations running beside the stack,
/// arrived.
fn automated(outcome: &Outcome) -> ExitCode {
    use lemonfiber_core::model::{Reloaded, Replayed, Searched};
    let unanswered = match outcome {
        Outcome::CrossSeed(report) => matches!(report.searched, Some(Searched::Unanswered { .. })),
        Outcome::Announce(report) => {
            matches!(report.reloaded, Some(Reloaded::Unanswered { .. }))
                || matches!(
                    report.replayed,
                    Some(Replayed::Unanswered { .. } | Replayed::Unsupported { .. })
                )
        }
        _ => false,
    };
    held(!unanswered)
}

/// What a member's flag of a subtitle, or the household's subtitle languages, come to: each
/// arrived, and a refusal of either already came back as a problem.
const fn for_a_member(_: &Outcome) -> ExitCode {
    ExitCode::SUCCESS
}

/// What playback statistics or a member's viewing history come to: each arrived, and a
/// record of viewing that could not be read or written already came back as a problem.
const fn recorded(_: &Outcome) -> ExitCode {
    ExitCode::SUCCESS
}

/// What a browser's playlist or a device let in by its code comes to: a device left out
/// of anything but a rehearsal failed, and anything else arrived.
fn on_a_device(outcome: &Outcome) -> ExitCode {
    held(!matches!(outcome, Outcome::Approved(report) if !report.approved && !report.rehearsed))
}

/// What the endpoints woken, the key a browser subscribes with, or what a wake said come
/// to: each arrived, and a refusal of any of them already came back as a problem.
const fn waking(_: &Outcome) -> ExitCode {
    ExitCode::SUCCESS
}

/// What the device keys listed or the authenticator metadata imported come to: each
/// arrived, and a refusal of either already came back as a problem.
const fn device_keyed(_: &Outcome) -> ExitCode {
    ExitCode::SUCCESS
}

/// What a choice about how the media is held comes to.
fn media_held(outcome: &Outcome) -> ExitCode {
    match outcome {
        // A held quality choice was not recorded — it needs the operator to
        // confirm a preset this machine would software-transcode, so a script sees
        // a non-zero result it can act on rather than a false success.
        Outcome::Quality(report) => choosing(report),
        // The music choice is recorded even when the service could not be reached, so
        // only a service that refused the change is a failure; a rehearsal or a service
        // still coming up has still recorded the choice.
        Outcome::Music(report) => music(report),
        Outcome::Subtitles(report) => subtitled(report),
        _ => ExitCode::SUCCESS,
    }
}

/// A subtitles command where any fetch it asked for went unanswered failed; any other
/// answer arrived.
fn subtitled(report: &lemonfiber_core::model::SubtitlesReport) -> ExitCode {
    if report.fetched.iter().any(|one| {
        matches!(
            one.outcome,
            lemonfiber_core::model::FetchOutcome::Unanswered { .. }
        )
    }) {
        ExitCode::from(FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}

/// A walk that met a problem failed; any other end of one is the walk done.
fn walked(report: &lemonfiber_core::model::WalkthroughReport) -> ExitCode {
    if report.state.is_a_problem() {
        ExitCode::from(FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}

/// What taking somebody out, choosing who comes back with a restore, or handing a device its
/// address comes to: a choice that is only said waits on its answer.
fn housed(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::Removal(report) => removing(report),
        Outcome::Handoff(report) => handed_off(report.state),
        Outcome::HouseholdChoice(report) if !report.done => ExitCode::from(VALIDATION),
        _ => ExitCode::SUCCESS,
    }
}

fn handed_off(state: HandoffState) -> ExitCode {
    match state {
        HandoffState::Failed => ExitCode::from(FAILURE),
        HandoffState::Unprovisioned => ExitCode::from(VALIDATION),
        HandoffState::Ready | HandoffState::Pending | HandoffState::Connected => ExitCode::SUCCESS,
    }
}

/// A diagnosis that found the stack broken, or could not tell, fails.
fn diagnosed(overall: Overall) -> ExitCode {
    match overall {
        Overall::Healthy | Overall::Degraded => ExitCode::SUCCESS,
        Overall::Broken | Overall::Unknown => ExitCode::from(FAILURE),
    }
}

/// A music choice fails only where the service refused it.
fn music(report: &MusicReport) -> ExitCode {
    if matches!(report.outcome, Some(Triggered::Failed { .. })) {
        ExitCode::from(FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}

/// A wiring with an ask nothing fills is the operator's configuration to fix.
fn wired(report: &WiringReport) -> ExitCode {
    if report.unfilled.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(VALIDATION)
    }
}

/// What checking a plugin's claims or conformance comes to: one that cannot be installed or
/// does not conform failed, and any other arrived.
fn plugin_checked(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::PluginClaims(read) => held(read.installable),
        Outcome::PluginConformance(read) => held(read.conforms),
        _ => ExitCode::SUCCESS,
    }
}

/// What proving a plugin's provenance or recording comes to: one that cannot be installed
/// or whose recording does not hold failed, and any other arrived.
fn plugin_proved(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::PluginProvenance(read) => held(read.installable),
        Outcome::PluginRecording(read) => held(read.holds),
        _ => ExitCode::SUCCESS,
    }
}

/// What adopting a stack already here, standing beside it or replacing it comes to.
fn migrated(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::Adoption(report) => adopting(report),
        Outcome::Beside(report) => standing(report),
        Outcome::Replacement(report) => replacing(report),
        _ => ExitCode::SUCCESS,
    }
}

/// Most answers are simply produced, so their success is that they arrived. A
/// diagnosis is different: a script runs it precisely to learn whether the stack
/// is healthy, so a broken or undetermined result must exit non-zero — reporting
/// success when nothing could be verified is the falsehood this product exists to
/// avoid.
pub(crate) fn settled(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::Doctor(report) => diagnosed(report.overall),
        // Seeding is run to make the wiring true, so leaving any of it unmade is a
        // non-zero result — but the two reasons differ. A refused conflict (two
        // curators on one root folder) is something the operator wrote that lemonfiber
        // will not act on until they resolve it, so it earns VALIDATION; work merely
        // left skipped or failed may complete on a re-run, so it stays FAILURE. A
        // script can then tell "fix your config" from "wait and retry".
        Outcome::Adoption(_) | Outcome::Beside(_) | Outcome::Replacement(_) => migrated(outcome),
        // An ask nothing fills is a stack that will not wire, and a script asking
        // what this stack wires to what is asking exactly that. It is the operator's
        // own configuration to fix, which is the code that says so.
        Outcome::Plugins(report) => installing(report),
        Outcome::PluginClaims(_) | Outcome::PluginConformance(_) => plugin_checked(outcome),
        Outcome::PluginProvenance(_) | Outcome::PluginRecording(_) => plugin_proved(outcome),
        Outcome::Wiring(report) => wired(report),
        Outcome::Settings(report) => applied(report),
        Outcome::Undo(report) => held(report.unsettled.is_empty()),
        Outcome::Substitution(report) => held(report.unran.is_empty() && report.unsettled.is_empty()),
        Outcome::Config(report) => configured(report),
        Outcome::Import(report) => carrying(report),
        Outcome::Seed(report) => seed_exit(report),
        // Anything left unmended is a non-zero result, and a run that only offered
        // has mended everything it carried out — which is none of it.
        Outcome::Repair(report) => repairing(report),
        Outcome::Quality(_) | Outcome::Music(_) | Outcome::Subtitles(_) => media_held(outcome),
        Outcome::SubtitleFlagged(_) | Outcome::SubtitleLanguages(_) => for_a_member(outcome),
        Outcome::PushEndpoints(_) | Outcome::PushKey(_) | Outcome::Wake(_) => waking(outcome),
        Outcome::Play(_) | Outcome::Approved(_) | Outcome::Renewed(_) => on_a_device(outcome),
        Outcome::DeviceKeys(_) | Outcome::DeviceKeyMetadata(_) => device_keyed(outcome),
        Outcome::Upgrade(report) => upgrade_exit(report),
        // A reset run without an offer that found edits to revert only previewed them —
        // like a held quality choice, it needs the operator's say-so, so a script sees a
        // non-zero result to act on. Both an edited stack file and a drifted connection
        // are pending reverts, so either one left unconfirmed is a non-zero result.
        // Confirmed, or with nothing to revert, it succeeded.
        Outcome::Reset(report) => reset_exit(report),
        // Taking somebody out of the household has the same three answers a forget
        // does. Unconfirmed is waiting on the operator's say-so, so a script reading
        // success would carry on as though the person were gone; a removal that reached
        // only the media server left an account behind that the next run has to take.
        //
        // A hand-off that could not go ahead failed, and one for somebody with no account
        // named somebody the media server does not hold, which is the operator's to put
        // right. Waiting on the person's device is not a failure: it is where every
        // hand-off stands between the code and the sign-in, and a script polling for the
        // sign-in reads the state rather than the code.
        Outcome::Removal(_) | Outcome::HouseholdChoice(_) | Outcome::Handoff(_) => housed(outcome),
        // Listing the credentials is a question, and asking one is never a failure —
        // including when the answer is that several have gone stale, which is an
        // advisory rather than a fault. What is a failure is a replacement that was
        // asked for and did not happen: a script that read that as success would go on
        // believing a credential had been rotated when the old one is still in force.
        Outcome::Credentials(inventory) => rotating(inventory),
        Outcome::Stored(report) => forgetting(&report.removal),
        // Accounting for the disk is a question, and asking one is never a failure —
        // including when the answer is that there is no room, which the report says
        // in words and which the commands that would fetch more refuse over. What is
        // a failure is a cleanup that was agreed to and could not finish.
        Outcome::Space(_) | Outcome::StopSeeding(_) => making_room(outcome),
        // A reading is a question and asking one is never a failure. A removal that
        // could not take everything left something behind, and a script that read
        // that as success would carry on believing the machine was clean.
        Outcome::Uninstall(report) => removing_it(&report.removal),
        // Accounting for the line is a question too, and one answer to it is a
        // failure a script has to be able to see: a limit that was handed to a
        // client and did not take is a setting the operator believes is in force
        // while the household's evening goes on being ruined.
        Outcome::Bandwidth(report) => sharing(report),
        // A client that was asked to pause and read back fetching is a pause the
        // operator believes is in force while the line is still being taken.
        Outcome::Pausing(report) => pausing(report),
        // A restore that overwrote nothing listed what it would overwrite and
        // stopped — like an unconfirmed reset, it is waiting on the operator's
        // say-so, so a script sees a non-zero result rather than a false success.
        Outcome::Restore(_) | Outcome::Copying(_) => copied(outcome),
        Outcome::Automations(_) | Outcome::CrossSeed(_) | Outcome::Announce(_) => automated(outcome),
        Outcome::PlaybackStats(_) | Outcome::ViewingHistory(_) => recorded(outcome),
        Outcome::Metrics(_) | Outcome::MetricsDashboard(_) | Outcome::Cleanup(_) => tended(outcome),
        Outcome::Update(report) => moving(report),
        Outcome::Lifecycle(report) => lifecycle(report),
        Outcome::Wizard(report) => setting_up(report),
        // Only a walk that stopped is a failure. One that finished worked; one still
        // downloading is working, and reporting that as a failure would contradict
        // the sentence that just told the operator nothing was cancelled; and one
        // that found the content already here answered the question it was asked.
        Outcome::Walkthrough(report) => walked(report),
        // A trace, a stuck-item listing, the household's requests or where the
        // household begins is a query — it answers where things are; asking is never a
        // failure, whatever the answer. A stack with no front door has been asked and
        // answered, so the answer arrives as one rather than as a code.
        //
        // A guard that ended is one too. It ended because the data location went,
        // which is the thing it was watching for, and it reports whether it got the
        // services stopped — so the report is the answer rather than the failure.
        Outcome::Version(_)
        | Outcome::Forms(_)
        | Outcome::Preview(_)
        // What the operator is told about was reported or changed; a write that could
        // not happen already comes back as a problem.
        | Outcome::Alerts(_)
        | Outcome::Migration(_)
        // The record arrived. That a change on it cannot be put back is what the read
        // was asked, not a failure to answer.
        | Outcome::History(_)
        | Outcome::Trace(_)
        | Outcome::Household(_)
        // The shelf arrived. That the media server would not say what is on it is
        // reported in the answer, for the same reason it is on the household read.
        | Outcome::Held(_)
        // Who is watching arrived, or that the media server would not say did.
        | Outcome::Playing(_)
        // A title, what was part-way through, a grant, a player's progress, the
        // channels, the guide and a live stream each arrived; what could not be done
        // already came back as a problem, and what could not be located or was not
        // placed is said in the answer.
        | Outcome::Title(_)
        | Outcome::PartWay(_)
        | Outcome::Granted(_)
        | Outcome::Watched(_)
        | Outcome::Channels(_)
        | Outcome::Guide(_)
        | Outcome::Tuned(_)
        // A page of a search and an ask each arrived; a refusal already came back as a
        // problem, and an ask already on its way is answered rather than refused.
        | Outcome::Askable(_)
        | Outcome::AskableKinds(_)
        | Outcome::Asked(_)
        // What is hosted is a reading, and an install or a removal that could not be
        // carried out already comes back as a problem — so a report here is one that
        // arrived, whatever it says stands.
        | Outcome::Hosting(_)
        | Outcome::FrontDoor(_)
        | Outcome::Stack(_)
        | Outcome::Settled(_)
        // A kind that could not be read is named in the answer, which still arrived.
        | Outcome::News(_)
        | Outcome::Stuck(_)
        | Outcome::Boot(_)
        | Outcome::Ran(_)
        | Outcome::Watcher(_)
        | Outcome::Queue(_)
        | Outcome::Status(_)
        | Outcome::Word(_)
        | Outcome::Glossary(_)
        | Outcome::Clients(_)
        // Where this copy stands is a reading too, and one that must never be a
        // failure: an availability check a script read as a non-zero result would be
        // this product making its own currency a precondition of running.
        | Outcome::SelfUpdate(_)
        | Outcome::Upkeep(_)
        // An invitation was made or it was not; a refusal already comes back as a
        // problem, so there is nothing for a code to tell apart here.
        | Outcome::Invitation(_)
        | Outcome::AdministratorReset(_)
        // Material was made, or a certificate was replaced or what replacing it costs
        // was said; anything that stopped either comes back as a problem.
        | Outcome::Pairing(_)
        | Outcome::Certificate(_)
        // A key was minted, listed or revoked; anything that refused comes back as a
        // problem.
        | Outcome::Minted(_)
        | Outcome::KeyClaim(_)
        | Outcome::Keys(_)
        | Outcome::DeviceKey(_)
        | Outcome::PushEndpoint(_)
        | Outcome::Notify(_)
        | Outcome::NotifyMine(_)
        | Outcome::Outbound(_)
        | Outcome::Provenance(_)
        | Outcome::PluginCatalogue(_)
        | Outcome::Catalogue(_)
        // A capture that was written and a bundle that was described are each an
        // answer that arrived, and a run that could not produce one comes back as
        // a problem rather than as an outcome with a code on it.
        | Outcome::Backup(_)
        | Outcome::Watch(_)
        | Outcome::Archives(_)
        | Outcome::Password(_)
        | Outcome::WalkthroughOffer(_)
        | Outcome::Logs(_)
        | Outcome::InFlight(_)
        | Outcome::Served(_)
        | Outcome::Surfaced(_)
        | Outcome::Admitting(_)
        | Outcome::Bundle(_) => ExitCode::SUCCESS,
    }
}

/// What accounting for the disk, or letting what is seeded go, comes to.
fn making_room(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::Space(report) => accounting(report),
        Outcome::StopSeeding(offer) => letting_go(offer),
        _ => ExitCode::SUCCESS,
    }
}

/// What the metrics pipeline, a dashboard drawn or library cleanup comes to: a dashboard's
/// and cleanup's answers arrived, and an apply cleanup refused already came back as a problem.
fn tended(outcome: &Outcome) -> ExitCode {
    match outcome {
        Outcome::Metrics(report) => metered(report.state),
        _ => ExitCode::SUCCESS,
    }
}

/// Success where the metrics pipeline is healthy or nothing in the stack declares an
/// exporter, and a failure while it is partial, stale or cannot keep what it scrapes.
fn metered(state: MetricsState) -> ExitCode {
    held(matches!(
        state,
        MetricsState::Healthy | MetricsState::Unconfigured
    ))
}

/// Success where what an author's checks hold to held, and a failure where it did not.
fn held(holds: bool) -> ExitCode {
    if holds {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(FAILURE)
    }
}

/// An exit code as it reads, so two can be compared.
///
/// `ExitCode` implements neither `PartialEq` nor `Debug`-free comparison, so every test
/// that checks one renders it first. Written once here — the module that owns exit codes —
/// rather than re-spelled in each of the seven that check them.
#[cfg(test)]
pub(crate) fn shown(code: std::process::ExitCode) -> String {
    format!("{code:?}")
}

/// A clean exit, as it reads.
#[cfg(test)]
pub(crate) fn success() -> String {
    shown(std::process::ExitCode::SUCCESS)
}

/// A quality choice held for the operator's confirmation is a non-zero result, and so is
/// a sync that could not write a curator it was asked to.
fn choosing(report: &lemonfiber_core::model::QualityReport) -> ExitCode {
    let refused = report.sync.iter().any(|synced| {
        matches!(
            synced.applied,
            Some(lemonfiber_core::model::SyncApplied::Refused { .. })
        )
    });
    match report.disposition {
        Disposition::Held => ExitCode::from(VALIDATION),
        Disposition::Synced | Disposition::WouldSync if refused => ExitCode::from(FAILURE),
        Disposition::Shown
        | Disposition::Recorded
        | Disposition::Rehearsed
        | Disposition::Reapplied
        | Disposition::WouldReapply
        | Disposition::Synced
        | Disposition::WouldSync => ExitCode::SUCCESS,
    }
}

/// A change by name that was turned away is something the operator wrote that lemonfiber
/// refused; a read, or a change staged, rehearsed or written, arrived.
fn configured(report: &lemonfiber_core::model::ConfigReport) -> ExitCode {
    match &report.review {
        Some(review) if review.stance == lemonfiber_core::reconfigure::Stance::Blocked => {
            ExitCode::from(VALIDATION)
        }
        _ if report.consumers.iter().any(|one| !one.reach.carried()) => ExitCode::from(FAILURE),
        _ => ExitCode::SUCCESS,
    }
}

/// A change or an entry made whose services were not restarted, one that could not ask the proofs
/// owed what it started, or that started a service a proof owed it did not hold for,
/// whether it was stopped again or not, did not arrive, nor did one a step after it did not
/// come through for.
fn applied(report: &lemonfiber_core::model::SettingsReport) -> ExitCode {
    let changed = report.change.as_ref().map(|change| {
        (
            (change.applied && change.unrestarted.is_some()) || change.unasked.is_some(),
            &change.stopped,
            &change.unstopped,
        )
    });
    let entered = report.entered.as_ref().map(|entered| {
        (
            (entered.held && entered.unrestarted.is_some()) || entered.unasked.is_some(),
            &entered.stopped,
            &entered.unstopped,
        )
    });
    let unsettled = changed
        .into_iter()
        .chain(entered)
        .any(|(unsettled, stopped, unstopped)| {
            unsettled || !stopped.is_empty() || !unstopped.is_empty()
        });
    if unsettled || !report.unsettled.is_empty() {
        ExitCode::from(FAILURE)
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests;
