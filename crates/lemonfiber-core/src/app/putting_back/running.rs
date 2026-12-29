//! The parts a reversal starts or stops again.

use crate::error::Problem;
use crate::journal::{Action, Undo};

use super::{Ctx, Left};

/// One part to start or stop again: the reversal, its service, and whether it is left
/// running.
pub(super) type Running = (Undo, String, bool);

/// `left` split into the parts to start or stop again and everything else.
pub(super) fn parted(left: &[Undo]) -> (Vec<Running>, Vec<Undo>) {
    let mut running = Vec::new();
    let mut rest = Vec::new();
    for undo in left {
        match &undo.action {
            Action::Run {
                service,
                running: up,
            } => {
                running.push((undo.clone(), service.clone(), *up));
            }
            _ => rest.push(undo.clone()),
        }
    }
    (running, rest)
}

/// Whether putting `undos` back takes a credential from a plugin.
pub(super) fn ending(undos: &[Undo]) -> bool {
    undos
        .iter()
        .any(|undo| matches!(undo.action, Action::Regrant { give: false, .. }))
}

/// Each service of a plugin that reads a credential putting `undos` back gives it again.
fn given_again(ctx: &Ctx, undos: &[Undo]) -> Vec<String> {
    let register = crate::app::plugins::read_or_empty(ctx);
    undos
        .iter()
        .filter_map(|undo| match &undo.action {
            Action::Regrant {
                plugin,
                grant,
                give: true,
            } => register
                .holds(plugin)
                .map(|one| crate::app::plugins::granting::readers(one, &grant.owner)),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Why putting `undos` back, which stops each of `stopping` and starts it again, is refused
/// over a data location that is not there; nothing where it is there or nothing that mounts it
/// would start.
pub(super) async fn unstartable(
    ctx: &Ctx,
    undos: &[Undo],
    stopping: &[String],
) -> Option<Box<Problem>> {
    let given = given_again(ctx, undos);
    let running = crate::settings::running(ctx, &given).await;
    let starting: Vec<String> = undos
        .iter()
        .filter_map(|undo| match &undo.action {
            Action::Run {
                service,
                running: true,
            } => Some(service.clone()),
            _ => None,
        })
        .chain(stopping.iter().cloned())
        .chain(running.unwrap_or(given))
        .collect();
    let refused = crate::app::engine::grounded::would(ctx, &starting)
        .await
        .err()?;
    let meaning = format!("Nothing was put back. {}", refused.meaning);
    Some(Box::new(Problem {
        meaning,
        ..*refused
    }))
}

/// Each of `running` carried out in the project in `stack`: the ones started or stopped, and each one that could
/// not be, with why.
pub(super) async fn ran(
    ctx: &Ctx,
    stack: &std::path::Path,
    running: &[Running],
) -> (Vec<Undo>, Vec<Left>) {
    let mut ran = Vec::new();
    let mut unran = Vec::new();
    for (undo, service, up) in running {
        match crate::app::engine::ran(ctx, stack, service, *up).await {
            Ok(()) => ran.push(undo.clone()),
            Err(because) => unran.push(Left {
                target: undo.target.clone(),
                because,
            }),
        }
    }
    (ran, unran)
}
