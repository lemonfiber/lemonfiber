//! What is kept of the listener between runs: its port, where a container reaches this
//! machine, where it was last served, and why it is not served where a run could not.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Opening;
use crate::app::Ctx;
use crate::config::paths::STACK_LISTENER;
use crate::platform::Environment;

/// The lock the run serving it holds for as long as it does.
const SERVING: &str = "stack-listener.serving.lock";

/// The lock an act that has it served holds for as long as it runs.
const ACTING: &str = "stack-listener.acting.lock";

/// Every lock held beside what is kept of it.
pub(crate) const LOCKS: [&str; 2] = [SERVING, ACTING];

/// Which run serves the listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Holder {
    /// The background job that scrapes the metrics.
    Metrics,
    /// A console.
    Console,
    /// An act, for as long as it runs.
    Act,
}

impl Holder {
    /// The run, as it is named to the operator.
    pub(super) const fn named(self) -> &'static str {
        match self {
            Self::Metrics => "lemonfiber metrics scrape",
            Self::Console => "lemonfiber ui",
            Self::Act => "another lemonfiber command",
        }
    }
}

/// What is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Record {
    /// Whether something here needs it.
    #[serde(default)]
    pub(super) wanted: bool,
    /// Its port, where one is drawn.
    #[serde(default)]
    pub(super) port: Option<u16>,
    /// The one IPv4 address the engine gives this machine in a container's hosts file.
    #[serde(default)]
    pub(super) gateway: Option<Ipv4Addr>,
    /// Why there is none, where the engine was asked and gave none.
    #[serde(default)]
    pub(super) ungiven: Option<String>,
    /// Why a fence stays closed to it, where it does.
    #[serde(default)]
    pub(super) closed: Option<String>,
    /// Where a run last served it.
    #[serde(default)]
    pub(super) served: Option<SocketAddr>,
    /// Which run that was.
    #[serde(default)]
    pub(super) by: Option<Holder>,
    /// Why the run that would serve it does not.
    #[serde(default)]
    pub(super) refused: Option<String>,
}

/// Why nothing is served where no port is drawn.
const UNDRAWN: &str = "no port is drawn for the stack's services to reach the core at";

/// Why no address is known where the engine was never asked for one.
const UNASKED: &str = "the engine was not asked where a container reaches this machine";

impl Record {
    /// Where the listener is served for `ctx`'s stack at `port`: this machine's loopback
    /// where the engine forwards containers there, the address the engine gives its host
    /// where it runs on this one, and nowhere otherwise.
    ///
    /// # Errors
    ///
    /// Why nowhere.
    pub(super) fn bound_at(&self, ctx: &Ctx, port: u16) -> Result<SocketAddr, String> {
        if ctx.settings.docker.is_remote() {
            return Err(
                "the engine runs on another machine, whose containers do not reach this one"
                    .to_owned(),
            );
        }
        if ctx.environment.resolves_host_gateway() {
            return Ok((Ipv4Addr::LOCALHOST, port).into());
        }
        if ctx.environment == Environment::Unsupported {
            return Err(
                "how this platform's engine lets a container reach it is not known".to_owned(),
            );
        }
        match self.gateway {
            Some(address) if takes_no_one_machine(address) => Err(format!(
                "the engine gives its host the address {address}, which is no one machine's"
            )),
            Some(address) => Ok((address, port).into()),
            None => Err(self.ungiven.clone().unwrap_or_else(|| UNASKED.to_owned())),
        }
    }

    /// Where the listener is served on the port kept.
    ///
    /// # Errors
    ///
    /// Why nowhere, no port being drawn among the reasons.
    pub(super) fn bound(&self, ctx: &Ctx) -> Result<SocketAddr, String> {
        let port = self.port.ok_or_else(|| UNDRAWN.to_owned())?;
        self.bound_at(ctx, port)
    }

    /// The port a run has served the listener on, where that is where it is served now.
    ///
    /// # Errors
    ///
    /// Why no run has.
    pub(super) fn reached(&self, ctx: &Ctx) -> Result<u16, String> {
        let bound = self.bound(ctx)?;
        if self.served == Some(bound) {
            return Ok(bound.port());
        }
        Err(self.refused.clone().unwrap_or_else(|| {
            format!(
                "nothing has served what the stack's services reach the core at on port {} yet",
                bound.port()
            )
        }))
    }

    /// What a fence is handed.
    ///
    /// # Errors
    ///
    /// Why there is nothing to hand one.
    pub(super) fn opening(&self, ctx: &Ctx) -> Result<Opening, String> {
        let port = self.reached(ctx)?;
        let address = self
            .gateway
            .ok_or_else(|| self.ungiven.clone().unwrap_or_else(|| UNASKED.to_owned()))?;
        match &self.closed {
            Some(why) => Err(why.clone()),
            None => Ok(Opening { address, port }),
        }
    }
}

/// Whether `address` names every machine, several, or whichever asks.
const fn takes_no_one_machine(address: Ipv4Addr) -> bool {
    address.is_unspecified()
        || address.is_loopback()
        || address.is_multicast()
        || address.is_broadcast()
}

/// Where it is kept, where anywhere is configured.
pub(super) fn at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::beside_env(ctx, STACK_LISTENER)
}

/// The lock the run serving the listener kept at `path` holds.
pub(super) fn serving(path: &Path) -> PathBuf {
    path.with_file_name(SERVING)
}

/// The lock an act having the listener kept at `path` served holds.
pub(super) fn acting(path: &Path) -> PathBuf {
    path.with_file_name(ACTING)
}

/// What is kept.
///
/// # Errors
///
/// Where there is nowhere to keep it, or it cannot be read.
pub(super) fn read(ctx: &Ctx) -> Result<Record, String> {
    let path = at(ctx).ok_or_else(|| NOWHERE.to_owned())?;
    crate::settings::kept::read(&path).map_err(|failure| failure.to_string())
}

/// Why nothing is kept where there is nowhere to.
const NOWHERE: &str = "there is no configuration directory to keep the port the stack's services \
                       reach the core at in";

/// Change what is kept.
///
/// # Errors
///
/// Where there is nowhere to keep it, or it cannot be read or written.
pub(super) fn changed(ctx: &Ctx, change: &mut dyn FnMut(&mut Record)) -> Result<(), String> {
    let path = at(ctx).ok_or_else(|| NOWHERE.to_owned())?;
    crate::settings::kept::changed(&path, &mut |kept: &mut Record| {
        change(kept);
        Ok(())
    })
    .map_err(|failure| failure.to_string())
}

/// Keep that nothing here needs the listener, where something did.
///
/// # Errors
///
/// Where what is kept cannot be read or written.
pub(super) fn unwanted(ctx: &Ctx) -> Result<(), String> {
    if at(ctx).is_none_or(|path| !path.exists()) || !read(ctx)?.wanted {
        return Ok(());
    }
    changed(ctx, &mut |kept| kept.wanted = false)
}
