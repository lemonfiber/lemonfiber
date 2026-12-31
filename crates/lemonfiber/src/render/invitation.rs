//! What to send somebody, and the one thing they should know before they accept.
//!
//! The shape is the answer first: who it is for, then the link to pass on. An operator
//! reading only the first two lines has everything they need to send the message.
//!
//! The codes beneath it are the same link, the join link and the address again, each for a
//! camera: somebody being invited is usually holding the phone they will watch on. A
//! one-time code is never drawn as one, because it is there to be typed.

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{
    Applied, Invitation, InvitationStanding, LimitPart, LimitStands, Linked,
};

use super::{qr, Lines};

// Where a device handed that address stands: the same address and the same code,
// asked about again once somebody has it.
mod handoff;

mod entering;

use handoff::handoff;

/// The invitation offered, or where a device handed its address stands.
pub(super) fn offered(outcome: &Outcome) -> Lines {
    match outcome {
        Outcome::Invitation(report) => invitation(report),
        Outcome::AdministratorReset(report) => entering::administrator(report),
        Outcome::Handoff(report) => handoff(report),
        _ => Lines::default(),
    }
}

/// What an operator is told after offering somebody an account.
fn invitation(report: &Invitation) -> Lines {
    let mut lines = Lines::default();
    if report.rehearsed {
        // First, because everything under it reads as an account that exists.
        lines.put("Nothing was made. This is what the invitation would say:".to_owned());
    }
    lines.put(match report.standing {
        InvitationStanding::Made | InvitationStanding::Waiting | InvitationStanding::Reset
            if report.entry.own_account.is_some() =>
        {
            entering::shared(report)
        }
        InvitationStanding::Made => format!(
            "{} is invited — send them this link, where they choose a password within {} hours",
            report.name, report.hours
        ),
        InvitationStanding::Waiting => format!(
            "{} was already invited, so here is a new link; an older one opens nothing",
            report.name
        ),
        InvitationStanding::Joined => format!("{} is already in the house", report.name),
        // Said as what stopped working and what is at stake, because both are things
        // the operator is about to be asked. The window is the same one an offer has,
        // counted from the reset — and what happens at the end of it is to an account
        // somebody has watched on, so this is the one place the consequence is spelled
        // out rather than left to the word "lapses".
        InvitationStanding::Reset => format!(
            "{}'s old password no longer works — send them this link, where they choose a new \
             one within {} hours, or nobody gets in to it until you invite them again",
            report.name, report.hours
        ),
    });
    if report.entry.shared_before {
        lines.put(entering::shared_before(report));
    }
    entering::link(&mut lines, &report.entry);
    let given_a_link =
        report.standing != InvitationStanding::Joined && report.entry.own_account.is_none();
    if report.rehearsed && given_a_link {
        lines.put(NO_LINK_YET.to_owned());
    }
    if report.entry.link.is_some() {
        lines.put("  Afterwards they sign in here:".to_owned());
    }
    lines.put(format!("  {}", report.address));
    lines.put(HOME_ONLY.to_owned());
    if let Some(caution) = &report.caution {
        lines.put(format!("  {caution}"));
    }
    if let Some(join) = &report.join {
        lines.put("  With the app, they open this instead:".to_owned());
        lines.put(format!("  {join}"));
    }
    if let Some(unjoinable) = &report.unjoinable {
        lines.put(format!("  {unjoinable}"));
    }
    entering::code(&mut lines, &report.entry);
    entering::signed_out(
        &mut lines,
        &report.name,
        (&report.entry.signed_out, report.rehearsed),
    );
    if let Some(applied) = &report.applied {
        granted(&mut lines, applied);
    }

    if let Some(link) = &report.entry.link {
        qr::labelled(
            &mut lines,
            "To choose a password or decline, point their phone's camera at this:",
            link,
        );
    }
    if let Some(join) = &report.join {
        qr::labelled(
            &mut lines,
            "To open it in the app, point their phone's camera at this:",
            join,
        );
    }
    qr::labelled(
        &mut lines,
        "To sign in from a browser, this:",
        &report.address,
    );

    if report.standing == InvitationStanding::Joined {
        return footer(lines, report);
    }

    lines.spaced(match &report.entry.own_account {
        Some(host) => format!("Tell them they sign in with the account they have at {host}."),
        None => format!(
            "Tell them they sign in as `{}`, with the password they choose.",
            report.name
        ),
    });

    // Said here because here is where somebody is being asked to join. Telling them
    // afterwards is telling them once they have already put their watching on a
    // machine somebody else administers.
    lines.put(WATCHED.to_owned());

    footer(lines, report)
}

/// What is left to say once the invitation itself has been said.
///
/// Both paths through this view end here — the one for somebody already in the house
/// as much as the one for a new account — so anything owed at the end is owed on
/// both, and there is one place it can be forgotten from rather than two.
fn footer(mut lines: Lines, report: &Invitation) -> Lines {
    // Said only where it is not the ordinary case. A member the request service
    // already knows about needs no line about it; one it does not is the partial
    // state, and the operator's next question is whether they must do anything.
    if report.linked == Linked::NotYet {
        lines.spaced(NOT_ASKING_YET.to_owned());
    }
    withdrawals(lines, report)
}

/// What the invitation lets them watch and ask for, where it set anything.
fn granted(lines: &mut Lines, applied: &Applied) {
    let mut watching = vec![if applied.every_library {
        "every library".to_owned()
    } else if applied.libraries.is_empty() {
        "no library".to_owned()
    } else {
        applied.libraries.join(", ")
    }];
    watching.extend(applied.limit.clone());
    watching.push(super::trace::unrated(applied.unrated).to_owned());
    lines.spaced(format!("They may watch: {}", watching.join("; ")));
    for said in not_as_chosen(applied) {
        lines.put(format!("  {said}"));
    }
    match (applied.asking, applied.requesting) {
        (Some(policy), _) => lines.put(format!("What they ask for: {}", policy.means())),
        (None, Linked::NotYet) => lines.put(NOT_HELD.to_owned()),
        (None, Linked::Made | Linked::NotTried) => {}
    }
    lines.put(format!("  {}", applied.filtering));
}

/// What is said where the media server does not hold just what was chosen, or that is not known.
fn not_as_chosen(applied: &Applied) -> Vec<String> {
    let named = |parts: &[LimitPart]| {
        let parts: Vec<&str> = parts.iter().map(|part| part.means()).collect();
        parts.join(", ")
    };
    let mut said = Vec::new();
    if applied.stands == Some(LimitStands::Differs) {
        said.push(format!(
            "This is what the media server holds, and they may watch more than you chose: it did \
             not keep {}, also after a second try. Run the same command again to set it again.",
            named(&applied.not_held)
        ));
    }
    if applied.stands == Some(LimitStands::NotKnown) {
        said.push(
            "It is not known whether the media server holds what you chose: it could not be read \
             afterwards. Run the same command again to set it again."
                .to_owned(),
        );
    }
    if !applied.narrower.is_empty() {
        said.push(format!(
            "The media server lets them watch less than you chose, as said above: {}. Some \
             servers have only fixed ages, as Plex has for the accounts in a Home, and take the \
             nearest one below.",
            named(&applied.narrower)
        ));
    }
    said
}

/// Said where the request service could not be told to hold what a narrowed member
/// asks for.
const NOT_HELD: &str = "What they ask for: the request service could not be told to \
    hold it for you, so it may arrive without anybody saying yes first.";

/// What the sweep took back on the way past, where it took anything.
fn withdrawals(mut lines: Lines, report: &Invitation) -> Lines {
    let said = [
        (
            &report.withdrawn,
            "Nobody claimed these in time, so they would be withdrawn:",
            "Nobody claimed these in time, so they have been withdrawn:",
        ),
        (
            &report.suspended,
            "Nobody claimed these in time, so they would be switched off and kept \
             for you to reissue:",
            "Nobody claimed these in time, so they have been switched off and kept \
             for you to reissue:",
        ),
    ];
    for (names, would, did) in said {
        if names.is_empty() {
            continue;
        }
        lines.spaced(if report.rehearsed { would } else { did });
        for name in names {
            lines.put(format!("  {name}"));
        }
    }
    for one in &report.not_taken_back {
        lines.spaced(one.said());
    }
    lines
}

/// Said where the account was made and the request service has not taken them up: it could
/// not be reached, or it was asked and did not make their account.
///
/// **The invitation is not held back for this.** The account somebody watches with is
/// on the media server and stands from the moment it is made — nothing has to be
/// running for them to claim it. Being able to *ask* for something is a second account
/// on a second service, and that one being down is worth a sentence rather than a
/// refusal.
///
/// It says there is nothing to undo, because the obvious fear on reading this is that
/// half a thing was made and somebody must go and tidy it up.
const NOT_ASKING_YET: &str = "The request service has not taken them up, so they can \
    watch but cannot ask for anything yet. Nothing is half-made and nothing needs \
    undoing — invite them again and it is asked once more.";

/// Said in a rehearsal, where the link would stand.
const NO_LINK_YET: &str = "  The link itself is made when this is really done.";

/// Where the address works, said beside the address rather than under it.
///
/// The stack is published to the home network and nowhere else. An address that
/// opens nothing from a phone on mobile data is not broken — it is being asked
/// from the wrong place, and somebody who was not told that reads a working
/// invitation as a dead link and gives up without saying so.
const HOME_ONLY: &str = "  It opens on the home network only, not from outside the house.";

/// What the household is owed before they accept.
///
/// The operator of this stack can see what everybody watches — the media server
/// keeps that and shows it to whoever administers it. Said plainly and without
/// softening: somebody deciding whether to accept an account is entitled to know
/// what accepting it means, and a sentence they have to go looking for is one they
/// will not find.
const WATCHED: &str = "  Tell them too: whoever runs this server can see what they watch and when.";

#[cfg(test)]
mod tests;
