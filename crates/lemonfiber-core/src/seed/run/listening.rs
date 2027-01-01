//! The listener the stack's services reach the core at, served while a pass wires them to
//! it, and what the pass says where nothing serves it once it has ended.

use crate::app::Ctx;
use crate::listener::{Drawing, Served, outlasting, readied};
use crate::seed::{State, Wiring};

/// What the report calls this connection.
const CONNECTION: &str = "The address the stack's services reach the core at";

/// The listener served for a pass over what is installed here, a port drawn as `drawing`
/// says: nothing on a rehearsal, where nothing here reaches the core, or where the stack or
/// the record of what is installed cannot be read, which the pass itself refuses.
pub(super) async fn served(ctx: &Ctx, drawing: Drawing) -> Option<Result<Served, String>> {
    if ctx.dry_run {
        return None;
    }
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let register = crate::app::plugins::read(ctx).ok()?;
    readied(ctx, &manifest, register.installed(), drawing)
        .await
        .transpose()
}

/// Let go of what a pass was `served`, and say where the listener then answers no more or
/// was served by nothing.
pub(super) async fn left(ctx: &Ctx, served: Option<Result<Served, String>>) -> Option<Wiring> {
    let reason = match served? {
        Ok(served) => outlasting(ctx, served).await.err()?,
        Err(why) => why,
    };
    Some(Wiring::settled(
        CONNECTION.to_owned(),
        State::Unmatched { reason },
    ))
}

#[cfg(test)]
mod tests;
