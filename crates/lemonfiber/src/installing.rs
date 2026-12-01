//! Whether a start installs the parts this build carries that its forms hold and this
//! machine has never run, as the operator answers it at a terminal.
//!
//! Only an explicit yes installs. A no, a stray return, a run with nobody at a terminal,
//! a machine-readable run and an install that could not be read each start nothing, and
//! are answered with the report that says what is on offer and how to take it, or why it
//! cannot be taken.

use lemonfiber_core::app::{dispatch, Command, Ctx, InstallsAgreed, Outcome};
use lemonfiber_error::Problem;

/// What is put to the operator when a start would install a part from this build.
pub(crate) const ASK_TO_INSTALL: &str = "Install from this build, offline, and start? [y/N]";

/// What the operator made of the installs a start offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Agreed {
    /// Nothing is on offer, so the start goes ahead as it always has.
    Nothing,
    /// The operator agreed, and this is the offer the start answers with every approval
    /// its installs list.
    Yes(InstallsAgreed),
    /// Something is on offer and nobody agreed to it.
    No,
}

/// Put the installs a start of `forms` offers to the operator, where `interactive` says
/// there is one to `ask`.
///
/// # Errors
///
/// Where the forms cannot be resolved.
pub(crate) async fn agreed(
    ctx: &Ctx,
    forms: &[String],
    interactive: bool,
    ask: &dyn Fn(&str) -> String,
) -> Result<Agreed, Box<Problem>> {
    let previewed = dispatch(
        Command::Preview {
            forms: forms.to_vec(),
        },
        ctx,
    )
    .await?;
    let plan = match previewed {
        Outcome::Preview(plan) if !plan.installing.is_empty() => plan,
        _ => return Ok(Agreed::Nothing),
    };
    let Some(offer) = plan.offer.filter(|_| interactive) else {
        return Ok(Agreed::No);
    };
    crate::render::moving::installing(&plan.installing, None).print();
    if !is_yes(&ask(ASK_TO_INSTALL)) {
        return Ok(Agreed::No);
    }
    let mut approved = Vec::new();
    for approval in plan.installing.iter().flat_map(|one| &one.approvals) {
        if !is_yes(&ask(&asking_to_approve(approval))) {
            return Ok(Agreed::No);
        }
        approved.push(approval.clone());
    }
    Ok(Agreed::Yes(InstallsAgreed { offer, approved }))
}

/// What is put to the operator for each approval an install on offer lists, apart from
/// the offer.
fn asking_to_approve(approval: &str) -> String {
    format!("Approve {approval}, apart from the offer? [y/N]")
}

/// The offer a start of `forms` answers, as the operator agrees to it at `ask`: none where
/// nothing is on offer or nobody agreed, nor where the forms do not resolve, which the
/// start then refuses in the pre-flight it shares with every lifecycle command.
pub(crate) async fn answered(
    ctx: &Ctx,
    forms: &[String],
    interactive: bool,
    ask: &dyn Fn(&str) -> String,
) -> Option<InstallsAgreed> {
    match agreed(ctx, forms, interactive, ask).await {
        Ok(Agreed::Yes(offer)) => Some(offer),
        Ok(Agreed::Nothing | Agreed::No) | Err(_) => None,
    }
}

/// Whether a typed answer agrees.
pub(crate) fn is_yes(said: &str) -> bool {
    matches!(said.trim().to_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
mod tests;
