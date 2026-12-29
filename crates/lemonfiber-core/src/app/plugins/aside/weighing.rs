//! Whether a version has the room to come on, asked before the one it replaces stops.

use std::path::Path;

use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::Installed;
use crate::space::starting::{to_come_on, Writes};

use super::{coming, moved, state, Aside};

/// Nothing where each service of `would` has the room it needs to start beneath `stack`, beside
/// what `was` keeps, which is copied first, and what `returning` puts back, which lies beside
/// what is there until it takes its place.
///
/// # Errors
///
/// The refusal, naming each service that is short, the disk, and how much.
pub(in crate::app::plugins) async fn roomy(
    ctx: &Ctx,
    (was, would): (&Installed, &Installed),
    stack: &Path,
    returning: Option<&Aside>,
) -> Result<(), Box<Problem>> {
    if would
        .services
        .iter()
        .all(|one| one.needs_free_mib.is_none())
    {
        return Ok(());
    }
    let mut writes = Vec::new();
    if let Some(at) = coming(ctx, &was.plugin) {
        let mut bytes = 0_u64;
        for placed in moved(was, would) {
            let weighs = state::weighs(ctx, stack, placed).await;
            bytes = bytes.saturating_add(weighs.unwrap_or_default());
        }
        writes.push(Writes { at, bytes });
    }
    writes.extend(returning.map(|aside| {
        Writes {
            at: stack.to_path_buf(),
            bytes: aside
                .weighs
                .values()
                .fold(0, |all, one| all.saturating_add(*one)),
        }
    }));
    to_come_on(ctx, would, &writes).await
}
