//! The operator's own credentials a third-party plugin is asked for: the service of it they
//! are handed to, and those it waits to be granted.

use lemonfiber_manifest::Manifest;

use crate::credential::Granted;
use crate::plugin::Owner;

use super::super::super::Ctx;

/// The service of `plugin`'s, by the id the operator knows it by, that `entrusted` is handed
/// to among `fillers`: the one its adapter fronts, or the filler itself where none does.
pub(crate) fn filled_by(
    fillers: &crate::wiring::Fillers,
    entrusted: crate::wiring::Entrusted,
    plugin: &str,
) -> Option<String> {
    entrusted
        .fillers(fillers)
        .find(|one| one.brought_by() == Some(plugin))
        .map(|one| fillers.fronted_by(one).unwrap_or(one).id.clone())
}

/// The operator's credentials third-party plugins wait to be granted, read each time the
/// doctor asks.
pub(crate) struct OperatorsWaiting {
    /// Where the record of what is installed and the wiring are read.
    ctx: Ctx,
    /// The stack's manifest.
    stack: Manifest,
}

impl OperatorsWaiting {
    /// The credentials waiting over `stack` and every installed plugin, read through `ctx`.
    pub(crate) fn of(ctx: &Ctx, stack: &Manifest) -> Self {
        Self {
            ctx: ctx.clone(),
            stack: stack.clone(),
        }
    }
}

#[async_trait::async_trait]
impl crate::doctor::withheld::Grants for OperatorsWaiting {
    async fn withheld(&self) -> Result<Vec<Granted>, ()> {
        let register = super::super::read(&self.ctx).map_err(drop)?;
        Ok(super::waiting(&self.ctx, &self.stack, register.installed())
            .iter()
            .filter(|(_, grant)| grant.owner == Owner::Operator)
            .map(|(plugin, grant)| Granted::waiting(plugin, grant))
            .collect())
    }
}
