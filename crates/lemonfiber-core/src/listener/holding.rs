//! Which run serves the listener: one at a time, by a lock the operating system lets go of
//! with the run that holds it, each other trying again at every look.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::drawing::{prepared, Drawing};
use super::record::{self, Holder};
use super::{asked, Listened, Untaken, LOOK};
use crate::app::Ctx;
use crate::config::held::{taken_elsewhere, Hold};

/// How often a run that keeps it served asks again whether anything here needs it.
const WAKE: Duration = Duration::from_secs(30);

/// How long its port may be held before another program is said to hold it, a run that has
/// just ended being given that long to let go of it.
const LET_GO: Duration = Duration::from_secs(5);

/// What one run holds of the listener.
#[derive(Default)]
pub(super) struct Standing {
    /// What it serves, where it does.
    open: Option<Open>,
    /// Since when its port has been held by something else.
    held_since: Option<Instant>,
    /// When it last asked whether anything here needs it.
    woken: Option<Instant>,
    /// Whether the address the engine gave was not this machine's.
    astray: bool,
}

/// The listener being served. Its port is closed before its lock is let go of.
struct Open {
    /// Where.
    at: SocketAddr,
    /// The certificate it presents, by its digest.
    pin: String,
    /// Its sockets.
    _answering: Box<dyn Listened>,
    /// The lock.
    _hold: Hold,
}

/// What one look came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Look {
    /// This run serves it.
    Here(SocketAddr),
    /// Another run holds it.
    Elsewhere,
    /// Nothing here needs it.
    Unwanted,
    /// Its port is still held, and may yet be let go of.
    Waiting,
    /// It cannot be served, and why.
    Refused(String),
}

impl Standing {
    /// Whether this run serves it.
    pub(super) const fn serves(&self) -> bool {
        self.open.is_some()
    }

    /// Whether it is time to ask again whether anything here needs it.
    fn wakes(&mut self) -> bool {
        let due = self.woken.is_none_or(|woken| woken.elapsed() >= WAKE);
        if due {
            self.woken = Some(Instant::now());
        }
        due
    }
}

/// Whether a run other than the one looking holds the listener.
pub(super) fn held_elsewhere(ctx: &Ctx) -> bool {
    record::at(ctx).is_some_and(|path| taken_elsewhere(&record::serving(&path)))
}

/// The listener kept served beside what else a run does, until this is dropped.
pub struct Keeping(tokio::task::JoinHandle<()>);

impl Drop for Keeping {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Keeping {
    /// Keep the listener served beside what else this run does, as `by`, until what this
    /// answers is dropped.
    #[must_use]
    pub fn beside(ctx: Ctx, by: Holder) -> Self {
        Self(tokio::spawn(kept_open(ctx, by)))
    }
}

/// Keep the listener served for as long as this runs, as `by`: only while no other run holds
/// it, and only where something here needs it, by the settings as they stand at each wake. A
/// wake that cannot read them asks nothing again and draws no port, and what is served stays
/// served. What each change comes to is said through the context's narrator.
async fn kept_open(ctx: Ctx, by: Holder) {
    if ctx.dry_run || !ctx.listening.serves() || record::at(&ctx).is_none() {
        return;
    }
    let mut now = Arc::new(ctx);
    let mut standing = Standing::default();
    let mut said = Look::Unwanted;
    loop {
        let woken = standing.wakes();
        if woken {
            if let Ok(read) = now.as_it_stands(false).await {
                now = read;
                reconsidered(&now, standing.astray).await;
            }
        }
        let look = looked(&now, by, &mut standing, woken).await;
        if look != said && look != Look::Waiting {
            if let Some(line) = line(&now, &look) {
                now.narrator.say(&line).await;
            }
            said = look;
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// What a look that differs from the last is said as, where it is worth saying.
fn line(ctx: &Ctx, look: &Look) -> Option<String> {
    match look {
        Look::Here(at) => Some(format!(
            "serving the address the stack's services reach the core at, on {at}"
        )),
        Look::Elsewhere => {
            let by = record::read(ctx)
                .ok()
                .and_then(|kept| kept.by)
                .map_or("another lemonfiber command", Holder::named);
            Some(format!(
                "the address the stack's services reach the core at is served by {by}, so this \
                 run does not serve it"
            ))
        }
        Look::Refused(why) => Some(format!("the stack's services cannot reach the core: {why}")),
        Look::Unwanted | Look::Waiting => None,
    }
}

/// Ask whether anything here needs the listener and keep the answer, drawing a port where
/// none is kept yet, and asking the engine again where a container reaches this machine
/// where that is not known or was `astray`, but not where the engine said it gives none.
/// Nothing is taken back while an act has it served, nor where what is installed cannot be
/// read.
async fn reconsidered(ctx: &Ctx, astray: bool) {
    let Some(fillers) = crate::seed::run::settled_fillers(ctx) else {
        return;
    };
    let Ok(kept) = record::read(ctx) else {
        return;
    };
    if super::needed(&fillers) {
        let unbound = kept.bound(ctx).is_err() && kept.ungiven.is_none();
        if !kept.wanted || unbound || astray {
            let _ = prepared(ctx, Drawing::First).await;
        }
        return;
    }
    if kept.wanted {
        let _ = taken_back(ctx);
    }
}

/// Keep that nothing here needs the listener, unless an act is having it served.
///
/// # Errors
///
/// Where what is kept cannot be read or written.
pub(super) fn taken_back(ctx: &Ctx) -> Result<(), String> {
    if record::at(ctx).is_some_and(|path| taken_elsewhere(&record::acting(&path))) {
        return Ok(());
    }
    record::unwanted(ctx)
}

/// Hold what `standing` serves to what is kept, serving it as `by` where no other run does,
/// the certificate read again where `whole`.
pub(super) async fn looked(ctx: &Ctx, by: Holder, standing: &mut Standing, whole: bool) -> Look {
    let kept = match record::read(ctx) {
        Ok(kept) => kept,
        Err(why) => return Look::Refused(why),
    };
    if !kept.wanted {
        *standing = Standing {
            woken: standing.woken,
            ..Standing::default()
        };
        return Look::Unwanted;
    }
    let at = match kept.bound(ctx) {
        Ok(at) => at,
        Err(why) => {
            standing.open = None;
            return Look::Refused(kept.refused.unwrap_or(why));
        }
    };
    if !whole && kept.served == Some(at) && standing.open.as_ref().is_some_and(|open| open.at == at)
    {
        return Look::Here(at);
    }
    let certificate = match asked::certificate(ctx) {
        Ok(certificate) => certificate,
        Err(why) => {
            standing.open = None;
            return refused(ctx, why, false);
        }
    };
    if standing
        .open
        .as_ref()
        .is_some_and(|open| open.at == at && open.pin == certificate.fingerprint)
    {
        return serving(ctx, at, by);
    }
    standing.open = None;
    let Some(hold) = record::at(ctx).and_then(|path| Hold::tried(&record::serving(&path))) else {
        standing.held_since = None;
        return Look::Elsewhere;
    };
    standing.astray = false;
    match ctx.listening.opened(ctx, at, &certificate).await {
        Ok(answering) => {
            standing.held_since = None;
            standing.open = Some(Open {
                at,
                pin: certificate.fingerprint,
                _answering: answering,
                _hold: hold,
            });
            serving(ctx, at, by)
        }
        Err(Untaken::Held(_)) => {
            let since = *standing.held_since.get_or_insert_with(Instant::now);
            if since.elapsed() < LET_GO {
                return Look::Waiting;
            }
            refused(
                ctx,
                format!(
                    "another program holds port {}, which they are told to reach it on; \
                     lemonfiber seed draws another port",
                    at.port()
                ),
                true,
            )
        }
        Err(why) => {
            standing.astray = matches!(why, Untaken::Elsewhere(_));
            refused(ctx, why.to_string(), false)
        }
    }
}

/// Keep that `by` serves it at `at`, without which no fence and no service is told of it.
fn serving(ctx: &Ctx, at: SocketAddr, by: Holder) -> Look {
    let kept = record::changed(ctx, &mut |kept| {
        kept.served = Some(at);
        kept.by = Some(by);
        kept.refused = None;
    });
    kept.map_or_else(Look::Refused, |()| Look::Here(at))
}

/// Keep `why` it is not served, and where `lost` that no run has served it there, since what
/// answers on its port is another program.
fn refused(ctx: &Ctx, why: String, lost: bool) -> Look {
    let _ = record::changed(ctx, &mut |kept| {
        kept.refused = Some(why.clone());
        if lost {
            kept.served = None;
        }
    });
    Look::Refused(why)
}

#[cfg(test)]
mod tests;
