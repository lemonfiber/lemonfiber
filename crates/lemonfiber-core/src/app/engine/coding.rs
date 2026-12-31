//! The codes the parts of a start are claimed with, asked of the operator before that start holds
//! the stack, and for what it installed once it holds it no longer: nobody waits behind somebody
//! at a keyboard.

use std::collections::BTreeSet;

use super::starts;
use crate::app::plugins::uncoded;
use crate::app::Ctx;
use crate::model::{LifecycleReport, Unsettled};
use crate::settings::run::{awaited, Awaited};
use crate::stack::compose::Action;

/// What the operator was asked before a start.
#[derive(Default)]
pub(super) struct Asked {
    /// Each code asked for, by its name in the secret store.
    settings: BTreeSet<String>,
    /// Each that could not be entered.
    pub(super) unsettled: Vec<Unsettled>,
}

/// Each code a part that `action` over `forms` holds waits for asked, and entered as an act of
/// its own; nothing for an action that starts nothing.
pub(super) async fn asked(ctx: &Ctx, forms: &[String], action: &Action) -> Asked {
    let mut asked = Asked::default();
    if starts(action) {
        asked.more(ctx, forms, action).await;
    }
    asked
}

impl Asked {
    /// Each code not asked for yet asked, now that `report` says what `action` over `forms` came
    /// to: that of a part it installed. What could not be entered is said in it, and each part
    /// that waits no longer is named no longer. Nothing is asked where it started nothing for
    /// want of an answer to what it offers to install.
    pub(super) async fn after(
        mut self,
        ctx: &Ctx,
        (forms, action): (&[String], &Action),
        report: &mut LifecycleReport,
    ) {
        if starts(action) && report.installing.is_empty() {
            self.more(ctx, forms, action).await;
            uncoded::still(ctx, &mut report.waiting);
        }
        report.unsettled.extend(self.unsettled);
    }

    /// Each code a part that `action` over `forms` holds waits for asked, but each asked before.
    async fn more(&mut self, ctx: &Ctx, forms: &[String], action: &Action) {
        let holds = |one: &Awaited| match action {
            Action::Start(named) if !named.is_empty() => {
                one.services.iter().any(|service| named.contains(service))
            }
            _ => {
                let joins = &one.installed.forms;
                forms.is_empty()
                    || joins.is_empty()
                    || joins.iter().any(|form| forms.contains(form))
            }
        };
        let waited = awaited(ctx).into_iter().filter(holds);
        let waited: BTreeSet<String> = waited.map(|one| one.setting).collect();
        let new: BTreeSet<String> = waited.difference(&self.settings).cloned().collect();
        let among = |one: &Awaited| new.contains(&one.setting);
        self.unsettled.extend(uncoded::asked(ctx, &among).await);
        self.settings.extend(new);
    }
}

#[cfg(test)]
mod tests;
