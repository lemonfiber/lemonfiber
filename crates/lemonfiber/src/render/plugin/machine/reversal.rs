//! What putting a failed install back came to, each change undone as it is said.

use lemonfiber_core::app::putting_back::Reversal;
use lemonfiber_core::journal::{Action, Undo};

use super::super::super::Lines;

/// What putting a failed install back came to.
///
/// Said in the rollback layer's own two lists rather than summarised: what went back,
/// and what did not with the reason each is still standing. A summary is where an
/// operator with something left on their machine stops being told which thing.
pub(crate) fn reversal(put_back: &Reversal) -> Lines {
    let mut lines = Lines::default();
    // The tense is the report's own flag rather than the caller's. A run that only said
    // what it would do and one that did it name the same changes, and a heading chosen
    // by whichever surface called this would be a second place for the two to disagree.
    let done = !put_back.rehearsed;
    lines.spaced(if done {
        "    It was put back:"
    } else {
        "    What would go back:"
    });
    for undo in &put_back.reversed {
        lines.put(format!("      {}", undone(undo)));
    }
    for left in &put_back.left {
        lines.put(format!(
            "      {} {} — {}",
            left.target,
            if done {
                "is still there"
            } else {
                "would be left"
            },
            left.because
        ));
    }
    if put_back.left.is_empty() {
        lines.put(if done {
            "      Nothing lemonfiber wrote for it is left on the machine."
        } else {
            "      Nothing lemonfiber wrote for it would be left on the machine."
        });
    }
    // What going back means beyond going back, which is neither of the two lists above:
    // it did not fail, so it is not what was left, and saying only that it went back
    // would send an operator looking for their files at an address that no longer
    // names them.
    for note in &put_back.noted {
        lines.put(format!(
            "      {} — {}",
            note.target,
            note.because.to_the_operator()
        ));
    }
    lines
}

/// One thing a reversal put back, said as what it did rather than as what it undid.
pub(super) fn undone(undo: &Undo) -> String {
    match &undo.action {
        Action::Delete { path } => format!("removed {path}"),
        Action::Withdraw { owner, path, .. } => format!("took {owner}'s region out of {path}"),
        Action::Rewind { path, .. } => format!("wrote {path} back as it was"),
        Action::Reseed { path, secret, .. } => {
            format!("wrote the old value of {secret} back into {path}")
        }
        Action::MoveBack { from, .. } => format!("moved {from} back"),
        Action::KeepCopy { to, .. } => format!("kept {to}"),
        // Every other shape is a change a plugin install never makes: it writes files
        // and regions and nothing else. Named rather than left to a wildcard so the day
        // one of them can appear here, somebody has to say what it reads as.
        Action::Remove { resource, .. } => format!("{resource} on {}", undo.target),
        Action::Restore { key, .. } => format!("put {key} back"),
        Action::RenameBack { from, to } => format!("moved {to} back to {from}"),
        Action::Repin { previous, .. } => format!("{} back to {previous}", undo.target),
        Action::Reconfigure { field, .. } => format!("put {field} back on {}", undo.target),
        Action::Revoke { name } => format!("revoked the key {name}"),
        Action::Reinstate { name } => format!("made the key {name} good again"),
        Action::RevokeDevice { name } => format!("revoked the device key {name}"),
        Action::PushEndpoint { name } => format!("left the push endpoint {name} as it stands"),
        Action::Refilter { .. } => format!("put the announce filter {} back", undo.target),
        Action::LeaveCleaned { path } => format!("left {path} cleaned out of the library"),
        Action::LetIn { member } => format!("left the device {member} let in as it stands"),
        Action::KeepMetadata { serial } => {
            format!("left the authenticator metadata numbered {serial} as it stands")
        }
        Action::ReinstateDevice { name } => format!("made the device key {name} good again"),
        Action::Resettle { name, .. } => format!("put the setting {name} back"),
        Action::Rehold { name, .. } => format!("put the secret {name} back"),
        Action::Regrant {
            plugin,
            grant,
            give: true,
        } => format!("granted {} to {plugin} again", grant.credential),
        Action::Regrant { plugin, grant, .. } => {
            format!(
                "ended {plugin}'s grant of {credential}; {plugin} may still hold it, and {} \
                 {credential} takes the copy back",
                lemonfiber_core::plugin::ROTATING,
                credential = grant.credential,
            )
        }
        Action::Leave { path } => format!("left the overlay {path} as it is"),
        Action::Unreplaced { service } => {
            format!("left the internal certificate of {service} as it is")
        }
        Action::Unmoved { service } => format!("left {service} on its plugin"),
        Action::Unrepinned => "left the certificate paired phones pin as it is".to_owned(),
        Action::Unsynced { curator } => format!("left {curator} as the quality sync left it"),
        Action::Unrouted { service } => {
            format!("left {service}'s way out of the machine as the apply handed it")
        }
        Action::Regrab { kind, title, .. } => format!(
            "grabbed the dropped release of {} title {title} again",
            kind.media_type()
        ),
        Action::Unask {
            unit, reference, ..
        } => format!(
            "asked the curator to remove the {} {reference} and to delete every file held for it",
            unit.noun()
        ),
        Action::Run {
            service,
            running: true,
        } => format!("started {service} again"),
        Action::Run { service, .. } => format!("stopped {service} again"),
    }
}
