//! A start of whole forms over the web API, and the yes it carries to the installs it
//! offers: the offer and every approval given apart from it.

use lemonfiber_core::app::{Command, InstallsAgreed};

use super::missing;
use crate::actions::Refused;

/// A start of whole forms, `up` or `switch` as `action` names it, carrying the yes to the
/// installs it offers.
pub(super) fn starting(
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
