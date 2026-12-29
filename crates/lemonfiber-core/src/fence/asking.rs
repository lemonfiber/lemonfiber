//! What the fence image answers about the engine it runs on, each answer from one
//! throwaway container of its own, removed once it ends.
//!
//! Whether the engine's containers can hold the rules a fence installs: `fence nftables`,
//! run on no network, holding no capability but `NET_ADMIN`, with a read-only root
//! filesystem and no mount. The addresses of the engine's host: `fence addresses`, run on
//! the host's network with every capability dropped, a read-only root filesystem and no
//! mount. Where a container reaches the engine's host: `fence gateway`, run on no network
//! with every capability dropped, a read-only root filesystem, no mount and the name the
//! containers know the host by in its hosts file.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use super::{GRANTED, HOLDS};
use crate::app::engine::registry::{one_off, Fetching};
use crate::plugin::program::MEBIBYTE;
use crate::ports::program::{Bound, Ended, Joined, Program, Ran, Run};
use crate::project::entry::{DROPPED, PROCESSES, SECURITY};

/// The argument the fence image answers its host's addresses under.
pub(crate) const ASKED: &str = "addresses";

/// The argument the fence image answers under whether the container it runs in can hold
/// the rules a fence installs.
pub(crate) const PROBED: &str = "nftables";

/// The argument after [`PROBED`] asking whether it can hold them with a let-through, a
/// carried port and its refusals reported.
pub(crate) const REPORTING: &str = "reported";

/// What the engine is asked when it is asked whether its containers hold the rules.
const PROBING: &str = "whether its containers can hold nftables rules";

/// The argument the fence image answers where a container reaches its host under.
pub(crate) const GATEWAY: &str = "gateway";

/// What the engine is asked when it is asked where a container reaches its host.
const REACHING: &str = "where a container reaches it";

/// What the engine says of a container on its host's network where it maps the users of its
/// containers to others.
const MAPPING: &str = "user namespaces are enabled";

/// Why the addresses of the engine's host are not known where it maps those users.
pub(crate) const MAPPED: &str = "Docker maps the users of its containers to others on this \
     machine (userns-remap), and lemonfiber cannot read the host's addresses there";

/// What to do where the engine maps those users.
pub(crate) const UNMAPPED: &str = "Where Docker maps the users of its containers to others, take \
     userns-remap out of its settings, usually /etc/docker/daemon.json, restart Docker and start \
     again. Docker keeps the containers and images it holds now apart from those it holds then, \
     so any others on this machine have to be made again";

/// The exit the fence image answers `fence nftables` and `fence gateway` with where the
/// container it ran in could not hold the rules, or was given no one address, having
/// written why.
const UNHELD: i64 = 1;

/// How long the engine is given to run it.
const WITHIN: Duration = Duration::from_secs(60);

/// The most of what it writes that is read.
const READ_AT_MOST: usize = 256 * 1024;

/// The memory it is held to, in bytes.
pub(crate) const MEMORY: i64 = 64 * MEBIBYTE;

/// The engine the fence image is run on, and whether it fetches the image first.
#[derive(Clone, Copy)]
pub(crate) struct Engine<'a> {
    /// Runs the image once.
    pub(crate) program: &'a dyn Program,
    /// What each run is made again with where the engine could not fetch the image; nothing
    /// where this machine may reach no registry, and the engine fetches no image then.
    pub(crate) fetching: Option<Fetching<'a>>,
}

/// What [`probed`] answers of the fence `image` a build pins, reaching nothing, or that it
/// pins none.
///
/// # Errors
///
/// Why they were not shown to hold them.
pub(crate) async fn pinned(engine: Engine<'_>, image: Option<&str>) -> Result<(), Unshown> {
    match image {
        Some(image) => probed(engine, image, &[]).await,
        None => Err(Unshown::Unasked(UNPINNED.to_owned())),
    }
}

/// Why the engine's containers were not shown to hold the rules a fence installs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unshown {
    /// They cannot, in the words the fence's image gave.
    Cannot(String),
    /// They were not asked, or answered nothing that can be read.
    Unasked(String),
}

impl Unshown {
    /// Why, in words.
    pub(crate) fn why(self) -> String {
        match self {
            Self::Cannot(why) | Self::Unasked(why) => why,
        }
    }
}

/// What `image` answers, run as `fence addresses` on the host's network.
///
/// # Errors
///
/// Why the engine's host answered nothing that can be read.
pub(crate) async fn asked(engine: Engine<'_>, image: &str) -> Result<Vec<IpAddr>, String> {
    let said = answered(engine, image, ASKED, (Joined::Host, None), "its addresses")
        .await
        .map_err(|why| {
            if why.contains(MAPPING) {
                format!("{MAPPED}: {why}")
            } else {
                why
            }
        })?;
    let held = super::kept(&said);
    if held.is_empty() {
        return Err("the engine's host answered no address that can be read".to_owned());
    }
    Ok(held)
}

/// Where a container reaches the engine's host, and why a fence lets nothing through to it,
/// where it does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gateway {
    /// The one IPv4 address the engine gives the host in a container's hosts file.
    pub(crate) address: Ipv4Addr,
    /// Why a fence stays closed to it, where it does.
    pub(crate) closed: Option<String>,
}

/// Where a container reaches the engine's host, as `image` answers it run as
/// `fence gateway`.
///
/// # Errors
///
/// Why it is not known: the engine gives the host no one IPv4 address, or was not asked or
/// answered nothing that can be read.
pub(crate) async fn gateway(engine: Engine<'_>, image: Option<&str>) -> Result<Gateway, Unshown> {
    let image = image.ok_or_else(|| Unshown::Unasked(UNPINNED.to_owned()))?;
    let named = Joined::HostNamed(crate::notify::events::HOST.to_owned());
    let ran = ran(
        engine,
        image,
        &[GATEWAY],
        (named, None),
        (&[], MEMORY),
        REACHING,
    )
    .await
    .map_err(Unshown::Unasked)?;
    match ran.ended {
        Ended::Exited(0) => {
            let said = text(ran.stdout).map_err(Unshown::Unasked)?;
            read_gateway(&said).ok_or_else(|| {
                Unshown::Unasked(format!(
                    "asked {REACHING}, the engine answered {:?} rather than an address",
                    said.trim()
                ))
            })
        }
        Ended::Exited(UNHELD) => Err(Unshown::Cannot(
            text(ran.stdout)
                .map_err(Unshown::Unasked)?
                .trim()
                .to_owned(),
        )),
        ended => Err(Unshown::Unasked(unanswered(ended, REACHING))),
    }
}

/// Why nothing is asked of a fence where this build pins none.
const UNPINNED: &str = "this build pins no fence image";

/// What `fence gateway` wrote: the address on its first line, and on a second why a fence
/// stays closed to it, where it does.
fn read_gateway(said: &str) -> Option<Gateway> {
    let mut lines = said.lines();
    let address = lines.next()?.trim().parse().ok()?;
    let closed = lines.next().map(|why| why.trim().to_owned());
    lines
        .next()
        .is_none()
        .then_some(Gateway { address, closed })
}

/// The addresses in the network namespace of the running container `container`, as `image`
/// answers, run as `fence addresses` joined to it.
///
/// # Errors
///
/// Why they could not be read.
pub(crate) async fn within(
    engine: Engine<'_>,
    image: &str,
    container: &str,
) -> Result<BTreeSet<IpAddr>, String> {
    let joined = Joined::Namespace(container.to_owned());
    let what = format!("the addresses in the network of {container}");
    let said = answered(engine, image, ASKED, (joined, None), &what).await?;
    Ok(super::kept(&said).into_iter().collect())
}

/// Whether the engine's containers hold the rules a fence installs, as `image` answers,
/// run as `fence nftables` followed by `reaching`, on no network holding no capability
/// but `NET_ADMIN`.
///
/// # Errors
///
/// Why they were not shown to hold them.
pub(crate) async fn probed(
    engine: Engine<'_>,
    image: &str,
    reaching: &[&str],
) -> Result<(), Unshown> {
    let args: Vec<&str> = std::iter::once(PROBED)
        .chain(reaching.iter().copied())
        .collect();
    let ran = ran(
        engine,
        image,
        &args,
        (Joined::Nothing, None),
        (&GRANTED, MEMORY),
        PROBING,
    )
    .await
    .map_err(Unshown::Unasked)?;
    match ran.ended {
        Ended::Exited(0) => {
            let said = text(ran.stdout).map_err(Unshown::Unasked)?;
            if super::holds(&said) {
                return Ok(());
            }
            Err(Unshown::Unasked(format!(
                "asked {PROBING}, the engine answered {:?} rather than {HOLDS:?}",
                said.trim()
            )))
        }
        Ended::Exited(UNHELD) => Err(Unshown::Cannot(format!(
            "the engine's containers cannot hold the nftables rules a fence installs: {}",
            text(ran.stdout).map_err(Unshown::Unasked)?.trim()
        ))),
        ended => Err(Unshown::Unasked(unanswered(ended, PROBING))),
    }
}

/// What the fence `image` writes, run once as `fence <command>` on `network` with `bound`
/// mounted where it is given, every capability dropped and a read-only root filesystem,
/// and removed once it ends.
///
/// # Errors
///
/// Why the engine's host, asked for `what`, answered nothing that can be read.
pub(crate) async fn answered(
    engine: Engine<'_>,
    image: &str,
    command: &str,
    (network, bound): (Joined, Option<Bound>),
    what: &str,
) -> Result<String, String> {
    let ran = ran(
        engine,
        image,
        &[command],
        (network, bound),
        (&[], MEMORY),
        what,
    )
    .await?;
    match ran.ended {
        Ended::Exited(0) => text(ran.stdout),
        ended => Err(unanswered(ended, what)),
    }
}

/// How the fence `image` ended and what it wrote, run once as `fence` with `args` on
/// `network` with `bound` mounted where it is given, every capability dropped but
/// `granted`, held to `memory` bytes with a read-only root filesystem, and removed once it
/// ends.
///
/// # Errors
///
/// Why the engine, asked for `what`, was not asked or answered more than is read.
pub(crate) async fn ran(
    engine: Engine<'_>,
    image: &str,
    args: &[&str],
    (network, bound): (Joined, Option<Bound>),
    (granted, memory): (&[&str], i64),
    what: &str,
) -> Result<Ran, String> {
    let run = confined(image, args, (network, bound), (granted, memory));
    run_once(engine, run, what).await
}

/// A run of `image` with `args` on `network` with `bound` mounted where it is given, every
/// capability dropped but `granted`, held to `memory` bytes with a read-only root filesystem
/// and nothing in its environment.
pub(crate) fn confined(
    image: &str,
    args: &[&str],
    (network, bound): (Joined, Option<Bound>),
    (granted, memory): (&[&str], i64),
) -> Run {
    Run {
        image: image.to_owned(),
        args: args.iter().map(|one| (*one).to_owned()).collect(),
        env: Vec::new(),
        user: None,
        security_opt: SECURITY.map(str::to_owned).to_vec(),
        cap_drop: DROPPED.map(str::to_owned).to_vec(),
        cap_add: granted.iter().map(|one| (*one).to_owned()).collect(),
        pids_limit: i64::from(PROCESSES),
        read_only: true,
        memory: Some(memory),
        sysctls: Vec::new(),
        bound,
        within: WITHIN,
        read_at_most: READ_AT_MOST,
        network,
        pull: false,
    }
}

/// How `run` ended and what it wrote, its image fetched first where `engine` may fetch it,
/// and its container removed once it ends.
///
/// # Errors
///
/// Why the engine, asked for `what`, was not asked or answered more than is read.
pub(crate) async fn run_once(engine: Engine<'_>, run: Run, what: &str) -> Result<Ran, String> {
    let most = run.read_at_most;
    let run = Run {
        pull: engine.fetching.is_some(),
        ..run
    };
    let ran = one_off(engine.program, engine.fetching, &run)
        .await
        .map_err(|unran| format!("the engine's host was not asked {what}: {unran}"))?;
    if ran.stdout.len() >= most {
        return Err(format!(
            "the engine's host answered more than the {most} bytes read, so what follows them \
             is not known"
        ));
    }
    Ok(ran)
}

/// Why the engine, asked for `what`, answered nothing, as it `ended`.
pub(crate) fn unanswered(ended: Ended, what: &str) -> String {
    match ended {
        Ended::Exited(status) => {
            format!("asked {what}, the engine's host exited {status} rather than answering")
        }
        Ended::Overran => format!(
            "asked {what}, the engine's host had not answered within {} seconds",
            WITHIN.as_secs()
        ),
    }
}

/// `stdout` as text, or why it is not.
fn text(stdout: Vec<u8>) -> Result<String, String> {
    String::from_utf8(stdout).map_err(|_| "the engine's host answered what is not text".to_owned())
}

#[cfg(test)]
mod tests;
