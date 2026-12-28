//! What the fence image answers about the engine it runs on, each answer from one
//! throwaway container of its own, removed once it ends.
//!
//! Whether the engine's containers can hold the rules a fence installs: `fence nftables`,
//! run on no network, holding no capability but `NET_ADMIN`, with a read-only root
//! filesystem and no mount. The addresses of the engine's host: `fence addresses`, run on
//! the host's network with every capability dropped, a read-only root filesystem and no
//! mount.

use std::collections::BTreeSet;
use std::net::IpAddr;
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

/// The exit the fence image answers `fence nftables` with where the container it ran in
/// could not hold the rules, having written why.
const UNHELD: i64 = 1;

/// How long the engine is given to run it.
const WITHIN: Duration = Duration::from_secs(60);

/// The most of what it writes that is read.
const READ_AT_MOST: usize = 256 * 1024;

/// The memory it is held to, in bytes.
const MEMORY: i64 = 64 * MEBIBYTE;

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
        None => Err(Unshown::Unasked(
            "this build pins no fence image".to_owned(),
        )),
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
    let said = answered(engine, image, ASKED, (Joined::Host, None), "its addresses").await?;
    let held = super::kept(&said);
    if held.is_empty() {
        return Err("the engine's host answered no address that can be read".to_owned());
    }
    Ok(held)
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
    let run = Run {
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
        bound,
        within: WITHIN,
        read_at_most: READ_AT_MOST,
        network,
        pull: engine.fetching.is_some(),
    };
    let ran = one_off(engine.program, engine.fetching, &run)
        .await
        .map_err(|unran| format!("the engine's host was not asked {what}: {unran}"))?;
    if ran.stdout.len() >= READ_AT_MOST {
        return Err(format!(
            "the engine's host answered more than the {READ_AT_MOST} bytes read, so what \
             follows them is not known"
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
