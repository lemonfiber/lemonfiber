//! What an install, an update or a removal would take from the outside watcher, as its reading
//! says it before anybody agrees to it.

use crate::app::Ctx;
use crate::plugin::{Installs, Register};

/// `installs`, with what the act it only reads would take from the outside watcher, where it
/// reads one.
pub(super) async fn read(ctx: &Ctx, installs: Installs) -> Installs {
    let Some(register) = leaving(super::read_or_empty(ctx), &installs) else {
        return installs;
    };
    Installs {
        watched: crate::seed::run::losing(ctx, &register).await,
        ..installs
    }
}

/// `held` as the act `installs` only reads would leave it; nothing where it reads none, or
/// carried one out.
fn leaving(mut held: Register, installs: &Installs) -> Option<Register> {
    if let Some(one) = &installs.removal {
        held.forget(&one.plugin);
        return (!one.removed).then_some(held);
    }
    if let Some(one) = &installs.update {
        let carried = one.install.recorded || one.stopped.is_some() || one.restored.is_some();
        held.replace(one.install.would.clone());
        return (!carried).then_some(held);
    }
    let one = installs.install.as_ref()?;
    let carried = one.recorded || one.reversed.is_some();
    held.replace(one.would.clone());
    (!carried).then_some(held)
}

#[cfg(test)]
mod tests;
