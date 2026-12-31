//! The parts a reversal starts or stops again.

use crate::automations::Taken;
use crate::error::{Diagnose as _, Problem};
use crate::journal::{Action, Undo};

use super::{Ctx, Left, Noted};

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

/// Take back the metrics renderer's key where `undos` stop it: before anything goes back, so a
/// reversal that ends part of the way leaves no key to what it stops.
///
/// # Errors
///
/// Where the key cannot be taken away.
pub(super) fn keyless(ctx: &Ctx, undos: &[Undo]) -> Result<Taken, Box<Problem>> {
    let stopped: Vec<&str> = undos
        .iter()
        .filter_map(|undo| match &undo.action {
            Action::Run {
                service,
                running: false,
            } => Some(service.as_str()),
            _ => None,
        })
        .collect();
    if stopped.is_empty() {
        return Ok(Taken::default());
    }
    crate::automations::renderer_key_taken_back(ctx, &stopped)
        .map_err(|failure| Box::new(failure.problem()))
}

/// What the metrics renderer `undos` put back in force is without until the stack is seeded.
pub(super) fn unkeyed(ctx: &Ctx, undos: &[Undo]) -> Vec<Noted> {
    undos
        .iter()
        .filter_map(|undo| match &undo.action {
            Action::Restore {
                key,
                value: Some(value),
                ..
            } if key == crate::wiring::FILLS_KEY => {
                let chosen = crate::wiring::Chosen::read(Some(value));
                let service = chosen.filler(&undo.target)?;
                crate::automations::renderer_unkeyed(ctx, &undo.target, service).map(|because| {
                    Noted {
                        target: service.to_owned(),
                        because: because.into(),
                    }
                })
            }
            _ => None,
        })
        .collect()
}

/// Whether putting `undos` back starts a service.
pub(super) fn starts(undos: &[Undo]) -> bool {
    undos
        .iter()
        .any(|undo| matches!(undo.action, Action::Run { running: true, .. }))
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
