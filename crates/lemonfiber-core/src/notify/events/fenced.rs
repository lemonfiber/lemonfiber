//! Where a service behind a fence reaches the core: at the one address its fence is opened to,
//! whatever address the operator wrote down for the rest.

use super::{Served, HOST};
use crate::app::Ctx;

/// Where a service behind a fence opened to the core reaches it, and the certificate it pins
/// there.
///
/// # Errors
///
/// Why its fence stays closed, or why the certificate cannot be read.
pub(crate) fn behind_a_fence(ctx: &Ctx) -> Result<Served, String> {
    let opening = crate::listener::opening(ctx)?;
    Ok(Served {
        base: format!("https://{HOST}:{}", opening.port),
        pin: crate::listener::pinned(ctx)?,
    })
}

#[cfg(test)]
mod tests;
