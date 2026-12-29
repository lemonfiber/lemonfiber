//! What a container finds at the address of a server outside the stack: the egress image, run
//! once as `egress line ask <path>` and removed, asks for that one path and says what
//! answered.
//!
//! It is started with the settings the line needs of its kernel, so an engine that refuses
//! them is found before anything is offered. It is handed the address and, where the operator agreed to one, the SHA-256 of a
//! certificate, and nothing secret: no mount, no capability, a read-only root filesystem.
//! It sends nothing to a server whose certificate neither a public authority vouches for nor
//! the operator agreed to, and says what that certificate's SHA-256 is.

use std::net::IpAddr;
use std::time::Duration;

use serde::Deserialize;

use super::{ADDRESS, CERTIFICATE_SHA256, KERNEL, RUN};
use crate::app::project::asking_engine;
use crate::app::Ctx;
use crate::fence::asking::{confined, run_once, unanswered};
use crate::plugin::program::MEBIBYTE;
use crate::ports::program::{Ended, Joined, Run};

/// The word it is run with after [`RUN`].
pub(crate) const ASK: &str = "ask";

/// The memory one asking is held to, in MiB.
const MEMORY_MIB: u32 = 64;

/// The exit it answers with where no server answered it, having written why.
const NOTHING_ANSWERED: i64 = 1;

/// How long the engine is given to run it: the time the program gives the server, and what
/// starting a container takes.
const WITHIN: Duration = Duration::from_secs(30);

/// What the engine is asked when it is asked what a container finds there.
const ASKING: &str = "what a container finds at the server's address";

/// Why nothing is asked where this build pins no egress image.
const UNPINNED: &str = "this build pins no image to ask with from inside the stack";

/// Where a container reached a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reached {
    /// The address its connection was opened to.
    pub(crate) address: IpAddr,
}

/// What a container found there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answered {
    /// A server presenting a certificate nobody vouches for or agreed to, asked nothing.
    Untrusted {
        /// The certificate's SHA-256.
        sha256: String,
    },
    /// The engine would not start a container with this one of the settings the line needs of
    /// its kernel, so no line could stand here.
    Unset {
        /// The setting.
        setting: String,
    },
    /// A server that answered.
    Told {
        /// Where it was reached.
        reached: Reached,
        /// The status it answered with.
        status: u16,
        /// Where it pointed, where it did.
        location: Option<String>,
        /// Its body.
        body: String,
    },
}

/// What the program writes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    address: IpAddr,
    certificate_sha256: Option<String>,
    trusted: bool,
    status: Option<u16>,
    location: Option<String>,
    body: Option<String>,
}

/// What a container finds asking for `path` at `address`, held to the certificate whose
/// SHA-256 is `held` where it is given.
///
/// # Errors
///
/// Why no server answered it, or it could not be asked.
pub(crate) async fn asked(
    ctx: &Ctx,
    address: &str,
    held: Option<&str>,
    path: &str,
) -> Result<Answered, String> {
    asked_of(ctx, lemonfiber_bundled::EGRESS, address, (held, path)).await
}

/// What [`asked`] answers, `image` being the egress this build pins.
async fn asked_of(
    ctx: &Ctx,
    image: Option<&str>,
    address: &str,
    (held, path): (Option<&str>, &str),
) -> Result<Answered, String> {
    let image = image.ok_or(UNPINNED)?;
    let outward = Joined::Outward(crate::notify::events::HOST.to_owned());
    let env = std::iter::once(format!("{ADDRESS}={address}"))
        .chain(held.map(|sha256| format!("{CERTIFICATE_SHA256}={sha256}")))
        .collect();
    let run = Run {
        env,
        within: WITHIN,
        sysctls: KERNEL
            .map(|(setting, value)| (setting.to_owned(), value.to_owned()))
            .to_vec(),
        ..confined(
            image,
            &[RUN, ASK, path],
            (outward, None),
            (&[], i64::from(MEMORY_MIB) * MEBIBYTE),
        )
    };
    let ran = match run_once(asking_engine(ctx), run, ASKING).await {
        Ok(ran) => ran,
        Err(why) => {
            return match KERNEL.iter().find(|(setting, _)| why.contains(setting)) {
                Some((setting, _)) => Ok(Answered::Unset {
                    setting: (*setting).to_owned(),
                }),
                None => Err(why),
            }
        }
    };
    let said = String::from_utf8_lossy(&ran.stdout);
    match ran.ended {
        Ended::Exited(0) => read(&said),
        Ended::Exited(NOTHING_ANSWERED) => Err(said.trim().to_owned()),
        ended => Err(unanswered(ended, ASKING)),
    }
}

/// What the program wrote, read.
fn read(said: &str) -> Result<Answered, String> {
    let unread = || format!("asked {ASKING}, the program answered what cannot be read");
    let said: Said = serde_json::from_str(said.trim()).map_err(|_| unread())?;
    if !said.trusted {
        return said
            .certificate_sha256
            .filter(|sha256| is_sha256(sha256))
            .map(|sha256| Answered::Untrusted { sha256 })
            .ok_or_else(unread);
    }
    Ok(Answered::Told {
        reached: Reached {
            address: said.address,
        },
        status: said.status.ok_or_else(unread)?,
        location: said.location,
        body: said.body.unwrap_or_default(),
    })
}

/// Whether `text` is a SHA-256 in lower-case hexadecimal.
pub(crate) fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
}

#[cfg(test)]
mod tests;
