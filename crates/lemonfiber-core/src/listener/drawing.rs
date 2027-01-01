//! The listener's port, drawn at random and kept, and the address a container reaches this
//! machine at, asked of the engine.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::time::Duration;

use super::Untaken;
use super::record::{self, Record};
use crate::app::Ctx;
use crate::fence::asking::{Gateway, Unshown};
use crate::ports::random::Random;

/// The first port drawn.
const FIRST: u16 = 20_000;

/// The last port drawn, beneath those every operating system hands out by itself.
const LAST: u16 = 32_767;

/// How many ports are drawn.
const SPAN: u16 = LAST - FIRST + 1;

/// How many ports are drawn before giving up on one nothing holds.
const DRAWN_AT_MOST: usize = 64;

/// How many looks a held port is given to be let go of before another is drawn.
const LOOKS: usize = 5;

/// How long between two of them.
const BETWEEN: Duration = Duration::from_secs(1);

/// When a port is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drawing {
    /// Where none is kept, and where another program holds the one that is: what a seed and
    /// an `up` do.
    Afresh,
    /// Only where none is kept: what everything else does.
    First,
}

/// Keep that the listener is wanted, where the engine says a container reaches this machine,
/// and a port drawn as `drawing` says. Whether the port or the address changed.
///
/// # Errors
///
/// Why no port could be drawn, which is kept too, or why nothing could be kept.
pub(super) async fn prepared(ctx: &Ctx, drawing: Drawing) -> Result<bool, String> {
    let before = record::read(ctx)?;
    let mut unasked = None;
    let answered = if ctx.settings.docker.is_remote() {
        None
    } else {
        Some(crate::app::project::gateway(ctx).await)
    };
    record::changed(ctx, &mut |kept| {
        unasked = answered
            .clone()
            .and_then(|answered| reached(kept, answered));
        kept.wanted = true;
        kept.refused = None;
    })?;
    let kept = record::read(ctx)?;
    let due = match kept.port {
        None => true,
        Some(_) => drawing == Drawing::Afresh && held_by_another(ctx, &kept).await,
    };
    if due {
        let port = drawn(ctx, &kept)
            .await
            .map_err(|why| unasked.unwrap_or(why));
        let mut noted = |kept: &mut Record| match &port {
            Ok(port) => {
                let theirs = kept.port.filter(|_| kept.port != before.port);
                kept.port = theirs.or(Some(*port));
            }
            Err(why) => kept.refused = Some(why.clone()),
        };
        record::changed(ctx, &mut noted)?;
        port?;
    }
    let after = record::read(ctx)?;
    Ok(after.port != before.port || after.gateway != before.gateway)
}

/// Take what the engine `answered` into `kept`, or answer why it was not asked where it
/// never said before: what it last said stays otherwise.
fn reached(kept: &mut Record, answered: Result<Gateway, Unshown>) -> Option<String> {
    match answered {
        Ok(gateway) => {
            kept.gateway = Some(gateway.address);
            kept.closed = gateway.closed;
            kept.ungiven = None;
            None
        }
        Err(Unshown::Cannot(why)) => {
            kept.gateway = None;
            kept.closed = None;
            kept.ungiven = Some(why);
            None
        }
        Err(Unshown::Unasked(why)) => kept.gateway.is_none().then_some(why),
    }
}

/// Whether another program holds the port `kept`: it stays held over every look, no run of
/// lemonfiber serves the listener there, and what answers there does not present this
/// machine's certificate.
async fn held_by_another(ctx: &Ctx, kept: &Record) -> bool {
    let Ok(at) = kept.bound(ctx) else {
        return false;
    };
    for look in 0..LOOKS {
        if look > 0 {
            tokio::time::sleep(BETWEEN).await;
        }
        if kept.served == Some(at) && super::holding::held_elsewhere(ctx) {
            return false;
        }
        if !matches!(ctx.listening.free(at).await, Err(Untaken::Held(_))) {
            return false;
        }
    }
    let presents = match super::asked::presented(ctx) {
        Ok(certificate) => ctx.listening.presents(at, &certificate.fingerprint).await,
        Err(_) => false,
    };
    !presents
}

/// A port nothing holds where the listener is served, no service of the stack publishes and
/// that is not the one `kept`.
async fn drawn(ctx: &Ctx, kept: &Record) -> Result<u16, String> {
    let published: BTreeSet<u16> = crate::app::preflight::published(ctx);
    for _ in 0..DRAWN_AT_MOST {
        let port = at_random(ctx.seams.random.as_ref()).ok_or_else(|| {
            "this machine would not supply the randomness a port is drawn with".to_owned()
        })?;
        if Some(port) == kept.port || published.contains(&port) {
            continue;
        }
        let at: SocketAddr = kept.bound_at(ctx, port)?;
        match ctx.listening.free(at).await {
            Ok(()) => return Ok(port),
            Err(Untaken::Held(_)) => {}
            Err(why) => return Err(why.to_string()),
        }
    }
    Err(format!(
        "no port from {FIRST} to {LAST} was found that nothing holds"
    ))
}

/// A port from [`FIRST`] to [`LAST`], each as likely as another; nothing where `random`
/// supplies no bytes.
fn at_random(random: &dyn Random) -> Option<u16> {
    let even = u16::MAX - u16::MAX % SPAN;
    for _ in 0..DRAWN_AT_MOST {
        let bytes: [u8; 2] = random.bytes(2)?.try_into().ok()?;
        let drawn = u16::from_be_bytes(bytes);
        if drawn < even {
            return Some(FIRST + drawn % SPAN);
        }
    }
    None
}

#[cfg(test)]
mod tests;
