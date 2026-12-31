//! What a watch stopped, written down where that can still be.

use tokio::runtime::Handle;

use crate::config::paths::JOURNAL;
use crate::journal::{Change, Kind};
use crate::stack::compose::Action;

use super::super::Ctx;
use super::asking::PATIENCE;

/// What the history calls a stop a watch made.
const OPERATION: &str = "watch";

/// Write down that a watch stopped `services`: as stops lemonfiber made itself, and in the
/// journal.
///
/// Best effort, and waited for only so long: the drive that was lost may hold the records too.
/// Nothing is written where the settings file they lie beside is not there.
pub(super) async fn recorded(ctx: &Ctx, services: &[String]) {
    let (ctx, services) = (ctx.clone(), services.to_vec());
    let at = Handle::current();
    let writing = tokio::task::spawn_blocking(move || at.block_on(written(&ctx, &services)));
    let _ = tokio::time::timeout(PATIENCE, writing).await;
}

async fn written(ctx: &Ctx, services: &[String]) {
    let env = ctx.settings.env_file.as_deref();
    let Some(env) = env.filter(|env| env.is_file()) else {
        return;
    };
    let action = Action::Stop(services.to_vec());
    let working = crate::app::at_work::begun(ctx);
    super::super::engine::halted::after(ctx, &action, services, working).await;
    let changes: Vec<Change> = services
        .iter()
        .map(|service| Change {
            at: ctx.stamp(),
            operation: OPERATION.to_owned(),
            target: service.clone(),
            kind: Kind::Ran {
                service: service.clone(),
                running: false,
            },
        })
        .collect();
    let _ = crate::app::recover::journalled(&env.with_file_name(JOURNAL), &changes);
}
