//! What a reversal leaves standing because only a service, a run or the operator can
//! put it back, named as the reversal says it was left.

use crate::journal::Action;

/// The name a reversal gives to what `action` changed and it cannot reach, or nothing
/// for an action a reversal reaches itself.
pub(super) fn named(action: &Action) -> String {
    match action {
        // Nothing here moves a version. What runs is what the materialised stack says
        // and what Compose was told to start, so a reversal reaching only the
        // environment file and the filesystem leaves this standing and says so.
        Action::Repin { previous, .. } => format!("version {previous}"),
        // A key is revoked by the reversal that puts back a named run, which holds the
        // clock and the narrator a revoke is heard through. A reversal of an interrupted
        // setup never meets one, and leaves it standing and says so if it ever did.
        Action::Revoke { name } | Action::Reinstate { name } => format!("the key {name}"),
        Action::RevokeDevice { name } | Action::ReinstateDevice { name } => {
            format!("the device key {name}")
        }
        Action::PushEndpoint { name } => format!("the push endpoint {name}"),
        Action::LetIn { member } => format!("the device {member} let in"),
        Action::Leave { path } => format!("the overlay {path}"),
        Action::Run { service, .. } => service.clone(),
        Action::Unreplaced { service } => format!("the internal certificate of {service}"),
        Action::Unmoved { service } => format!("{service} on its plugin"),
        Action::Unrepinned => crate::companion::PINNED.to_owned(),
        Action::Unsynced { curator } => format!("{curator}'s custom formats and scores"),
        Action::Regrab { .. } => "a stuck download dropped".to_owned(),
        Action::Unask { kept, whole, .. } if *whole => format!("the ask {kept}"),
        Action::Unask { kept, .. } => {
            format!("the ask {kept}, for the rest of what the house held in part")
        }
        _ => String::new(),
    }
}
