//! The address setup hands over, once the stack it started is up.
//!
//! Setup is the one moment an operator is certain to be watching, and the question
//! they will be asked next is not an operational one — it is "what do I open?", from
//! somebody in the next room. So the run that just built the stack ends by saying
//! what to send them, rather than leaving it to be asked for later by somebody who
//! does not know there is a command for it.
//!
//! Asked of the core through the same command every other surface asks, so what
//! setup prints and what `lemonfiber front-door` prints cannot come to be different
//! answers about one stack. What is here is only which two of that answer's lines
//! belong at the end of a setup: the name and the address. The rest of it — what
//! else is on the network and why none of it is the door — is a question, and this
//! is not the moment somebody is asking it.

use lemonfiber_core::app::standing::{Unready, Unserved};
use lemonfiber_core::app::surfacing::Answer;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, Surfacing};
use lemonfiber_core::error::Problem;
use lemonfiber_core::model::FrontDoorReport;

/// What setup says about the front door, once the stack is up.
///
/// Nothing at all where the answer could not be had. It is the last thing setup adds
/// and the least of what setup did: everything above has already reported on a stack
/// this broken, and a second complaint about it here would only bury them.
pub(super) async fn handed(ctx: &Ctx) -> Vec<String> {
    match dispatch(
        Command::FrontDoor(lemonfiber_core::app::Doorway::default()),
        ctx,
    )
    .await
    {
        Ok(Outcome::FrontDoor(report)) => {
            let mut lines = said(&report);
            let weighed = dispatch(Command::Surface(Surfacing::Weighed), ctx).await;
            lines.extend(unready(weighed).iter().map(awaited));
            lines
        }
        _ => Vec::new(),
    }
}

/// What `weighed` says this machine is not set up for yet, of what a household would be
/// offered: nothing where it is no such answer.
fn unready(weighed: Result<Outcome, Box<Problem>>) -> Vec<Unready> {
    match weighed {
        Ok(Outcome::Surfaced(Answer::Standing(standing))) => standing.unready,
        _ => Vec::new(),
    }
}

/// One thing the household cannot do yet, and how it is set up later.
fn awaited(unready: &Unready) -> String {
    match unready.action {
        Unserved::Play => format!(
            "Watching in a browser isn't set up yet: {} Everything else works without it, and \
             lemonfiber doctor says how to add it.",
            unready.said
        ),
        Unserved::Invite => unready.said.clone(),
    }
}

/// The address to hand the household, or what stands in the way of there being one.
///
/// Two shapes rather than one, because the two are different errands. There is an
/// address: it is read out, and what is worth knowing about it goes under it. There
/// is not: the answer's own sentence already says which absence this is and what to
/// do about it, and paraphrasing it here would be a second account of a thing that
/// already has one.
fn said(report: &FrontDoorReport) -> Vec<String> {
    let mut lines = vec![String::new()];
    match (&report.service, &report.address) {
        (Some(service), Some(address)) => {
            lines.push(format!("Send your household to {service}:"));
            lines.push(format!("  {}", address.url));
            if let Some(caution) = &address.caution {
                lines.push(format!("  {caution}"));
            }
        }
        _ => lines.push(report.meaning.clone()),
    }
    lines
}

#[cfg(test)]
mod tests;
