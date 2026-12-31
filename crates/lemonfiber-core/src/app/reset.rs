//! The full reset — putting the stack back to lemonfiber's own state.
//!
//! Drift is preserved by default: an operator's edit is theirs to keep. A reset is the
//! escape hatch from that — the explicit, confirmed decision to let lemonfiber's state
//! win and discard the edits. Because it discards work, it names exactly what will be
//! lost first, and does nothing until the offer that reading made is answered; the reset
//! reads it again when it runs and refuses where anything moved.

use crate::error::codes::stack::RESET_MOVED;
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::model::{ResetReport, StackEdit, Unstopped};

use super::engine::{claimed, released};
use super::Ctx;

/// The parts a reset's offer is named over, in the order it is built.
const OFFERED: [&str; 3] = [
    "the edits it reverts",
    "the connections it reverts",
    "the parts it could not claim back",
];

/// Revert the stack to lemonfiber's state, or — until its offer is answered — preview what
/// that would discard.
///
/// # Errors
///
/// Returns the [`Problem`] a surface renders when the record of installed plugins cannot
/// be read, a file cannot be written, the offer answered is
/// not the one a reading makes now, or another operation holds the stack longer than a reset
/// that was agreed to waits for it.
pub(crate) async fn reset(
    ctx: &Ctx,
    agreement: Option<String>,
) -> Result<ResetReport, Box<Problem>> {
    if agreement.is_none() {
        return read(ctx, None).await;
    }
    let claim = claimed(ctx, OPERATION).await?;
    let put_back = async {
        let now = ctx.as_it_stands(false).await?;
        let now = claim.working(&now);
        Box::pin(read(&now, agreement)).await
    }
    .await;
    released(claim).await;
    put_back
}

/// What a reset is called where it holds the stack.
const OPERATION: &str = "reset";

/// [`reset`], holding the stack where its offer is answered.
async fn read(ctx: &Ctx, agreement: Option<String>) -> Result<ResetReport, Box<Problem>> {
    let (reverted, (reverted_connections, not_put_back, unstopped), manifest) =
        reading(ctx, false).await?;
    let standing = offer(&reverted, &reverted_connections, &not_put_back);
    let Some(answered) = agreement else {
        let guards = crate::app::plugins::guarding::rehearsed(ctx, &manifest).await;
        return Ok(ResetReport {
            rehearsed: false,
            reverted,
            reverted_connections,
            not_put_back,
            unstopped,
            confirmed: false,
            offer: standing,
            unsettled: Vec::new(),
            watched: crate::seed::run::lost(None, guards.iter()),
            guards,
        });
    };
    let moved = crate::agreement::differs(&answered, &standing, &OFFERED);
    if !moved.is_empty() {
        return Err(Box::new(reset_moved(&moved, &standing)));
    }
    let (reverted, (reverted_connections, not_put_back, unstopped), manifest) =
        reading(ctx, true).await?;
    let guards = crate::app::plugins::guarding::taken(ctx, &manifest).await;
    Ok(ResetReport {
        rehearsed: false,
        reverted,
        reverted_connections,
        not_put_back,
        unstopped,
        confirmed: true,
        offer: standing,
        unsettled: crate::seed::run::left(Vec::new(), guards.iter()),
        watched: crate::seed::run::lost(None, guards.iter()),
        guards,
    })
}

/// The offer a reading of a reset makes: each edit it reverts, then each connection, then
/// each part it could not claim back, with how it stands.
fn offer(
    reverted: &[StackEdit],
    connections: &[String],
    not_put_back: &[crate::seed::Wiring],
) -> String {
    let edits: Vec<&str> = reverted
        .iter()
        .flat_map(|edit| [edit.path.as_str(), edit.diff.as_str()])
        .collect();
    let connections: Vec<&str> = connections.iter().map(String::as_str).collect();
    let unput: Vec<&str> = not_put_back
        .iter()
        .flat_map(|wiring| [Some(wiring.connection.as_str()), standing(&wiring.state)])
        .flatten()
        .collect();
    crate::agreement::parted(&[&edits, &connections, &unput])
}

/// How a connection a reset came to as `state` stands where the reset did not put it
/// back, as its offer names it: failed, refused, skipped, unmatched, not granted, or a
/// restart that left a sibling as it is. A connection it did put back stands as nothing.
const fn standing(state: &crate::seed::State) -> Option<&'static str> {
    use crate::seed::State;
    match state {
        State::Failed { .. } => Some("failed"),
        State::Refused { .. } => Some("refused"),
        State::Skipped { .. } => Some("skipped"),
        State::Unmatched { .. } => Some("unmatched"),
        State::NotGranted { .. } => Some("not granted"),
        State::LeftOff { .. } => Some("left off"),
        State::Restarted { left: Some(_), .. } => Some("left as it is"),
        _ => None,
    }
}

/// A reset answering a reading of it that has since moved.
fn reset_moved(moved: &[&str], standing: &str) -> Problem {
    Problem::new(
        RESET_MOVED,
        "That reset was agreed to against a different reading of what it would revert",
        format!(
            "Since it was read, {} changed, so nothing was reverted. Agreeing to it now would \
             be agreeing to lose something nobody read.",
            moved.join(" and ")
        ),
        Remedy::new("Read what a reset would revert again, and answer the name it prints")
            .with_detail(format!("the offer standing now is {standing}")),
    )
    .in_state(State::Guided)
}

/// Each connection a reset reverts, each it could not put back, and each service a stop of
/// a part it could not claim back left running.
type Connections = (Vec<String>, Vec<crate::seed::Wiring>, Vec<Unstopped>);

/// What a reset reverts, carried out where `confirm` and only read otherwise, and the
/// stack it was read against.
async fn reading(
    ctx: &Ctx,
    confirm: bool,
) -> Result<(Vec<StackEdit>, Connections, lemonfiber_manifest::Manifest), Box<Problem>> {
    let record = super::targets::beside_env(ctx, crate::config::paths::MATERIALISED);
    let into = ctx.settings.stack_dir.as_deref();

    let mut reverted = if confirm {
        super::materialise::reset_stack(
            ctx.seams.confined.as_ref(),
            ctx.stack,
            into,
            record.as_deref(),
            &ctx.settings.unmanaged,
        )
        .map(|(_, edits)| edits)
    } else {
        super::materialise::pending_reverts(
            ctx.seams.confined.as_ref(),
            ctx.stack,
            into,
            record.as_deref(),
            &ctx.settings.unmanaged,
        )
    }
    .map_err(|failure| Box::new(failure.problem()))?;
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|failure| Box::new(failure.problem()))?;
    super::project::rooted(ctx)?;
    let register = super::plugins::read(ctx)?;
    let project = super::project::current(ctx, &manifest, register.installed());
    let pass = if confirm {
        super::project::Pass::Reset
    } else {
        super::project::Pass::Preview
    };
    reverted.extend(
        super::project::materialised(ctx, &project.text, pass)
            .map_err(|failure| Box::new(failure.problem()))?,
    );
    if confirm {
        super::project::overlaid(ctx)?;
        super::project::secrets_written(ctx, &manifest, register.installed())
            .map_err(|failure| Box::new(failure.problem()))?;
    }

    // The connections a drifted service value reverts — the download-client categories the
    // operator changed. Read-only unless confirmed, so a preview lists them without writing.
    let (wirings, unstopped) = super::seed::reset_connections(ctx, confirm).await;
    let (not_put_back, reverting): (Vec<_>, Vec<_>) = wirings
        .into_iter()
        .partition(|wiring| standing(&wiring.state).is_some());
    let reverted_connections = reverting
        .into_iter()
        .map(|wiring| wiring.connection)
        .collect();

    Ok((
        reverted,
        (reverted_connections, not_put_back, unstopped),
        manifest,
    ))
}

#[cfg(test)]
mod tests;
