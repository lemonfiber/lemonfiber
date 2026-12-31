//! What somebody gets in with, as the operator reads it: the link, a one-time code, where a
//! reset signed them out, and another administrator's new password.

use lemonfiber_core::model::{
    AdministratorReset, EnteredBefore, Invitation, InvitationEntry, InvitationStanding,
    ResetSignedOut, SignedOutHow,
};

use super::Lines;

/// Said under a link whose page is not encrypted on its way.
const UNENCRYPTED: &str = "  What they type there is not encrypted: anybody listening in on your \
    home network could read it.";

/// What is said first of somebody the media server is shared with, who accepts with an account
/// they have outside the stack.
pub(super) fn shared(report: &Invitation) -> String {
    let (name, hours) = (&report.name, report.hours);
    let host = report.entry.own_account.as_deref().unwrap_or_default();
    let invited = if report.standing == InvitationStanding::Waiting {
        "was already invited, so the invitation was dated again"
    } else {
        "is invited"
    };
    format!("{name} {invited} — they accept it at {host}, with the account they have there, within {hours} hours")
}

/// What is said where the media server was shared with them before, and not by lemonfiber.
pub(super) fn shared_before(report: &Invitation) -> String {
    let hours = report.hours;
    format!(
        "  The media server was shared with them already, and not by lemonfiber. That share is \
         taken back too if they do not accept within {hours} hours."
    )
}

/// Whether somebody was in the account made for `name` before its password stood, where this act
/// made one.
pub(super) fn before(lines: &mut Lines, name: &str, entered: Option<EnteredBefore>) {
    let Some(entered) = entered else {
        return;
    };
    lines.spaced(match entered {
        EnteredBefore::Nobody => "Nobody was in the account before its password stood.",
        EnteredBefore::PutOut => {
            "Somebody was in the account for a moment, before its password stood. They were \
             signed out and it got a new password, so nothing of it is left."
        }
        EnteredBefore::NotKnown => {
            "The media server does not say whether somebody was in the account before its password \
             stood. This signs out whoever was, and gives a new link to send instead:"
        }
    });
    if let Some(command) = entered.to_be_sure(name) {
        lines.put(format!("  {command}"));
    }
}

/// The personal link, with what is worth knowing of it.
pub(super) fn link(lines: &mut Lines, entry: &InvitationEntry) {
    let Some(link) = &entry.link else {
        return;
    };
    lines.put(format!("  {link}"));
    lines.put("  It works once. Whoever opens it first can choose the password.".to_owned());
    if entry.encrypted == Some(false) {
        lines.put(UNENCRYPTED.to_owned());
    }
}

/// The one-time code, where one was asked for.
pub(super) fn code(lines: &mut Lines, entry: &InvitationEntry) {
    if let Some(code) = &entry.code {
        lines.spaced(format!("One-time code, not shown again: {}", grouped(code)));
        lines.put(
            "  They type it as their password on the television, without the space. It works once."
                .to_owned(),
        );
    } else if entry.with_code {
        lines.spaced("A one-time code would be given with it.".to_owned());
    }
}

/// `code` in two groups, which is easier to read across a room.
fn grouped(code: &str) -> String {
    match code.split_at_checked(code.len() / 2) {
        Some((first, last)) => format!("{first} {last}"),
        None => code.to_owned(),
    }
}

/// Where a reset signed `name` out and where not, with the command for a lost device, or the
/// one that goes ahead with it where this only said what it comes to.
pub(super) fn signed_out(
    lines: &mut Lines,
    name: &str,
    (places, rehearsed): (&[ResetSignedOut], bool),
) {
    let Some((first, rest)) = places.split_first() else {
        return;
    };
    lines.spaced(first.said.clone());
    for place in rest {
        lines.put(place.said.clone());
    }
    for place in places {
        let Some(command) = place.for_a_lost_device(name, rehearsed) else {
            continue;
        };
        let lead = if rehearsed && place.how != SignedOutHow::StillSignedIn {
            "To go ahead"
        } else {
            "For a lost device"
        };
        lines.put(format!("  {lead}: {command}"));
    }
}

/// Another administrator's new password, shown this once.
pub(super) fn administrator(report: &AdministratorReset) -> Lines {
    let mut lines = Lines::default();
    match &report.password {
        Some(password) => {
            lines.put(format!(
                "{} administers the media server. Their new password, not shown again:",
                report.name
            ));
            lines.put(format!("  {}", password.as_str()));
            lines.put("  Pass it on, and have them change it at the media server.".to_owned());
        }
        None => lines.put(format!(
            "Nothing was changed. {} administers the media server, so they would get a new \
             password, shown here once.",
            report.name
        )),
    }
    if report.restored {
        lines.spaced(format!(
            "{} is an administrator again: an earlier reset that was cut off had taken that \
             right. If somebody took it away on purpose since, take it away again.",
            report.name
        ));
    }
    signed_out(
        &mut lines,
        &report.name,
        (&report.signed_out, report.rehearsed),
    );
    lines
}

#[cfg(test)]
mod tests;
