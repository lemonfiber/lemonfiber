//! What the listener answers when it is asked: from this machine, by its certificate, and
//! from inside the network of a service that is given its address.

use super::record;
use super::HOSTED;
use crate::app::Ctx;
use crate::certificate::Kept;
use crate::fence::asking::Engine;
use crate::plugin::Installed;
use crate::ports::program::{Ended, Joined};

/// The argument the fence image answers whether the core is reached under.
const REACH: &str = "reach";

/// What the engine is asked where a service is asked whether it reaches the core.
const REACHING: &str = "whether a service reaches the core";

/// The exit the fence image answers `fence reach` with where nothing was reached, having
/// written why.
const UNREACHED: i64 = 1;

/// The certificate the listener presents: the web interface's, made where none is kept.
///
/// # Errors
///
/// Why there is none.
pub(super) fn certificate(ctx: &Ctx) -> Result<Kept, String> {
    let kept_in = ctx
        .settings
        .companion
        .as_deref()
        .ok_or_else(|| UNKEPT.to_owned())?;
    crate::certificate::kept_or_made(ctx.seams.confined.as_ref(), kept_in)
        .map_err(|why| format!("the certificate the web interface presents cannot be read: {why}"))
}

/// The digest of the certificate the listener presents, which a service pins.
///
/// # Errors
///
/// Why there is none.
pub(crate) fn pinned(ctx: &Ctx) -> Result<String, String> {
    certificate(ctx).map(|certificate| certificate.fingerprint)
}

/// Why there is no certificate where there is nowhere to keep one.
const UNKEPT: &str = "there is no configuration directory to keep the web interface's \
                      certificate in, so no service is handed an address to reach the core at";

/// Where a service reaches the core on the port a run has served the listener on, and the
/// digest of the certificate it pins there.
///
/// # Errors
///
/// Why no service is told one, naming the command that has it served.
pub(crate) fn reached(ctx: &Ctx) -> Result<(u16, String), String> {
    let certificate = certificate(ctx)?;
    let port = record::read(ctx)
        .and_then(|kept| kept.reached(ctx))
        .map_err(|why| served_by(&why))?;
    Ok((port, certificate.fingerprint))
}

/// Whether the listener answers now, asked from this machine and held to its certificate.
///
/// # Errors
///
/// Why it does not, naming the command that has it served.
pub(crate) async fn answers(ctx: &Ctx) -> Result<(), String> {
    let kept = record::read(ctx).map_err(|why| served_by(&why))?;
    let at = kept.bound(ctx).map_err(|why| served_by(&why))?;
    let certificate = certificate(ctx).map_err(|why| served_by(&why))?;
    if ctx.listening.presents(at, &certificate.fingerprint).await {
        return Ok(());
    }
    Err(served_by(&kept.refused.unwrap_or_else(|| {
        format!("nothing presenting its certificate answers at {at}")
    })))
}

/// `why` the listener does not answer, with the command that has it served.
fn served_by(why: &str) -> String {
    format!(
        "the address the stack's services reach the core at does not answer: {why}. To have it \
         served for as long as this machine runs: {HOSTED}"
    )
}

/// Each service of `installed` that is handed the listener's address, by its id.
pub(crate) fn reaching(installed: &[Installed]) -> Vec<String> {
    installed
        .iter()
        .flat_map(|one| {
            one.services
                .iter()
                .filter(|placed| crate::plugin::reaches_host(one, placed))
                .map(|placed| placed.service.clone())
        })
        .collect()
}

/// What asking from inside a service's network came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Inside {
    /// The listener's port is reached there.
    Reached,
    /// It is not, and why.
    Unreached(String),
    /// It was not asked, and why.
    Unasked(String),
}

/// Whether the listener's port is reached from inside the network of the container
/// `namespace`, as the fence `image` answers it, run once as `fence reach` joined to that
/// network with every capability dropped.
pub(crate) async fn reached_inside(
    engine: Engine<'_>,
    image: Option<&str>,
    namespace: &str,
    port: u16,
) -> Inside {
    let Some(image) = image else {
        return Inside::Unasked("this build pins no fence image to ask with".to_owned());
    };
    let port = port.to_string();
    let ran = crate::fence::asking::ran(
        engine,
        image,
        &[REACH, &port],
        (Joined::Namespace(namespace.to_owned()), None),
        (&[], crate::fence::asking::MEMORY),
        REACHING,
    )
    .await;
    match ran {
        Err(why) => Inside::Unasked(why),
        Ok(ran) => match ran.ended {
            Ended::Exited(0) => Inside::Reached,
            Ended::Exited(UNREACHED) => {
                Inside::Unreached(String::from_utf8_lossy(&ran.stdout).trim().to_owned())
            }
            ended => Inside::Unasked(crate::fence::asking::unanswered(ended, REACHING)),
        },
    }
}

#[cfg(test)]
mod tests;
