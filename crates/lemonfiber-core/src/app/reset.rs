//! The full reset — putting the stack back to lemonfiber's own state.
//!
//! Drift is preserved by default: an operator's edit is theirs to keep. A reset is the
//! escape hatch from that — the explicit, confirmed decision to let lemonfiber's state
//! win and discard the edits. Because it discards work, it names exactly what will be
//! lost first, and does nothing until the offer that reading made is answered; the reset
//! reads it again when it runs and refuses where anything moved.

use crate::error::codes::stack::RESET_MOVED;
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::model::ResetReport;

use super::Ctx;

/// The parts a reset's offer is named over, in the order it is built.
const OFFERED: [&str; 6] = [
    "the edits it reverts",
    "the connections it reverts",
    "the connections it could not put back",
    "the parts and services it stops",
    "the files it writes",
    "the guards it moves",
];

/// Revert the stack to lemonfiber's state, or — until its offer is answered — preview what
/// that would discard.
///
/// # Errors
///
/// Returns the [`Problem`] a surface renders when the record of installed plugins cannot
/// be read, a file cannot be written, or the offer answered is
/// not the one a reading makes now.
pub(crate) async fn reset(
    ctx: &Ctx,
    agreement: Option<String>,
) -> Result<ResetReport, Box<Problem>> {
    let (mut read, manifest) = reading(ctx, false).await?;
    read.guards = crate::app::plugins::guarding::rehearsed(ctx, &manifest).await;
    read.watched = crate::seed::run::lost(None, read.guards.iter());
    read.offer = offer(&read);
    let Some(answered) = agreement else {
        read.pending = read.would_change();
        read.records = records(ctx).filter(|_| read.pending);
        return Ok(read);
    };
    let moved = crate::agreement::differs(&answered, &read.offer, &OFFERED);
    if !moved.is_empty() {
        return Err(Box::new(reset_moved(&moved, &read.offer)));
    }
    let records = records(ctx).filter(|_| read.would_change());
    let (done, manifest) = reading(ctx, true).await?;
    let guards = crate::app::plugins::guarding::taken(ctx, &manifest).await;
    Ok(ResetReport {
        confirmed: true,
        offer: read.offer,
        unsettled: crate::seed::run::left(Vec::new(), guards.iter()),
        watched: crate::seed::run::lost(None, guards.iter()),
        guards,
        records,
        ..done
    })
}

/// Where lemonfiber keeps its own records, which every reset that changes something writes.
fn records(ctx: &Ctx) -> Option<String> {
    let kept = super::targets::beside_env(ctx, crate::config::paths::MATERIALISED)?;
    Some(kept.parent()?.display().to_string())
}

/// The offer `read`, a reading of a reset, makes: each edit it reverts, each connection it
/// reverts, each it could not put back with how it stands, each part it stops with what is
/// stopped with it, each file it writes and each guard it moves.
fn offer(read: &ResetReport) -> String {
    let edits: Vec<&str> = read
        .reverted
        .iter()
        .flat_map(|edit| [edit.path.as_str(), edit.diff.as_str()])
        .collect();
    let connections: Vec<&str> = read
        .reverted_connections
        .iter()
        .map(String::as_str)
        .collect();
    let unput: Vec<&str> = read
        .not_put_back
        .iter()
        .flat_map(|wiring| [Some(wiring.connection.as_str()), standing(&wiring.state)])
        .flatten()
        .collect();
    let stops: Vec<&str> = read
        .stops
        .iter()
        .flat_map(|stop| std::iter::once(&stop.part).chain(&stop.services))
        .map(String::as_str)
        .collect();
    let writes: Vec<&str> = read.writes.iter().map(String::as_str).collect();
    let guards: Vec<&str> = read
        .guards
        .iter()
        .filter(|guard| guard.why.is_none())
        .flat_map(|guard| [guard.plugin.as_str(), guard.service.as_str()])
        .collect();
    crate::agreement::parted(&[&edits, &connections, &unput, &stops, &writes, &guards])
}

/// How a connection a reset came to as `state` stands where the reset did not put it
/// back, as its offer names it: failed, refused, skipped, unmatched, not granted, or a
/// restart that left a sibling as it is. A connection it did put back stands as nothing.
pub(crate) const fn standing(state: &crate::seed::State) -> Option<&'static str> {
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

/// What a reset reverts, carried out where `confirm` and only read otherwise, and the
/// stack it was read against.
async fn reading(
    ctx: &Ctx,
    confirm: bool,
) -> Result<(ResetReport, lemonfiber_manifest::Manifest), Box<Problem>> {
    let record = super::targets::beside_env(ctx, crate::config::paths::MATERIALISED);
    let into = ctx.settings.stack_dir.as_deref();
    let refused = |failure: crate::stack::Failure| Box::new(failure.problem());
    let unkept = |failure: crate::config::store::Failure| Box::new(failure.problem());

    let super::materialise::Reverting {
        edits: mut reverted,
        mut writes,
    } = if confirm {
        super::materialise::reset_stack(
            ctx.seams.confined.as_ref(),
            ctx.stack,
            into,
            record.as_deref(),
            &ctx.settings.unmanaged,
        )
    } else {
        super::materialise::pending_reverts(
            ctx.seams.confined.as_ref(),
            ctx.stack,
            into,
            record.as_deref(),
            &ctx.settings.unmanaged,
        )
    }
    .map_err(refused)?;
    let manifest = ctx.stack.checked_manifest(ctx.today()).map_err(refused)?;
    super::project::rooted(ctx)?;
    let register = super::plugins::read(ctx)?;
    let project = super::project::current(ctx, &manifest, register.installed());
    let pass = if confirm {
        super::project::Pass::Reset
    } else {
        super::project::Pass::Preview
    };
    writes.extend(super::project::unwritten(ctx, &project.text).map_err(refused)?);
    let secrets =
        super::project::secrets_unwritten(ctx, &manifest, register.installed()).map_err(unkept)?;
    writes.extend(super::project::unlabelled(ctx, &project.text, &secrets));
    writes.extend(secrets);
    if confirm {
        super::project::overlaid(ctx)?;
        super::project::secrets_written(ctx, &manifest, register.installed()).map_err(unkept)?;
    }
    reverted.extend(super::project::materialised(ctx, &project.text, pass).map_err(refused)?);
    let writes = writes
        .into_iter()
        .map(|path| path.display().to_string())
        .collect();

    // The connections a drifted service value reverts — the download-client categories the
    // operator changed. Read-only unless confirmed, so a preview lists them without writing.
    let (wirings, unstopped, stops) = super::seed::reset_connections(ctx, confirm).await;
    let (not_put_back, reverting): (Vec<_>, Vec<_>) = wirings
        .into_iter()
        .partition(|wiring| standing(&wiring.state).is_some());
    let reverted_connections = reverting
        .into_iter()
        .map(|wiring| wiring.connection)
        .collect();

    Ok((
        ResetReport {
            reverted,
            reverted_connections,
            not_put_back,
            stops,
            writes,
            unstopped,
            ..ResetReport::default()
        },
        manifest,
    ))
}

#[cfg(test)]
mod tests;
