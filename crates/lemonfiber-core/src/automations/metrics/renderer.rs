//! The key a renderer reads the metrics store with: minted for it alone, kept only as its
//! digest, and taken nowhere but at the query endpoint.

use std::net::IpAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::app::admitting::{Caller, Door};
use crate::app::Ctx;
use crate::config::paths::METRICS_RENDERER;
use crate::error::codes::automation::QUERY_REFUSED;
use crate::error::{Problem, Remedy, State};
use crate::ports::digest::sha256;

/// The digest of the key the renderer reads with, where one was minted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Keyed {
    /// The renderer's key, as its SHA-256.
    #[serde(default)]
    pub key: Option<String>,
}

/// Where the digest is kept, where anywhere is configured.
pub(super) fn at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::beside_env(ctx, METRICS_RENDERER)
}

/// Take `presented` where it is the renderer's key, counted as an answer from `from` like
/// any key presented.
///
/// # Errors
///
/// [`QUERY_REFUSED`] where it is not, and the wait wrong answers have earned where they
/// have.
pub(super) async fn admitted(
    ctx: &Ctx,
    presented: &str,
    from: Option<IpAddr>,
) -> Result<(), Box<Problem>> {
    let now = ctx.seams.clock.now();
    let attempts = &ctx.admitting.attempts;
    let ticket = attempts
        .taken_at_a_key(from, now)
        .await
        .map_err(Caller::held)?;
    if !holds(ctx, presented) {
        return Err(refused());
    }
    attempts.right(&ticket, Door::Key, now).await;
    Ok(())
}

/// Whether `presented` is the key the renderer was minted.
fn holds(ctx: &Ctx, presented: &str) -> bool {
    let presented = sha256(presented);
    at(ctx)
        .and_then(|path| crate::settings::kept::read::<Keyed>(&path).ok())
        .and_then(|kept| kept.key)
        .is_some_and(|digest| crate::keys::same(&digest, &presented))
}

/// The refusal of a query that came without the renderer's key.
fn refused() -> Box<Problem> {
    Box::new(
        Problem::new(
            QUERY_REFUSED,
            "That key was minted for no renderer".to_owned(),
            "Nothing was read.",
            Remedy::new("Provision the renderer again, so it is handed its key"),
        )
        .in_state(State::Guided),
    )
}
