//! What an undo put back that another program holds, handed to it again.

use super::Noted;
use crate::app::Ctx;
use crate::journal::{Action, Change, Undo};

/// What putting `run` back leaves otherwise than it was, known before anything is undone.
pub(super) fn foretold(run: &[&Change]) -> Vec<Noted> {
    crate::automations::foretold(run)
        .into_iter()
        .map(|(target, because)| Noted {
            target,
            because: because.into(),
        })
        .collect()
}

/// What `undos` put back of what another program holds, handed to it again: the indexers kept
/// out of cross-seeding and the announce filters. What of it did not come through.
pub(super) async fn rehanded(ctx: &Ctx, undos: &[Undo]) -> Vec<Noted> {
    let left_out = |undo: &Undo| {
        matches!(&undo.action, Action::Resettle { name, .. }
            if name == crate::settings::own::CROSS_SEED_EXCLUDED)
    };
    let refiltering = |undo: &Undo| matches!(undo.action, Action::Refilter { .. });
    let mut noted = Vec::new();
    if undos.iter().any(left_out) {
        let still = Box::pin(crate::seed::run::rehanded(ctx)).await;
        noted.extend(still.into_iter().flatten().map(|one| Noted {
            target: one.step,
            because: one.why.followed_by(&format!(". {}", one.remedy.action)),
        }));
    }
    if undos.iter().any(refiltering) {
        let still = Box::pin(crate::automations::filters_rehanded(ctx)).await;
        noted.extend(still.map(|why| Noted {
            target: crate::automations::FILTERING.to_owned(),
            because: format!("the announce watcher does not have all of it yet: {why}").into(),
        }));
    }
    noted
}
