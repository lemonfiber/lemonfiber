//! A command the container engine runs again where a registry refused an image for its
//! rate limit or one pinned by its digest could not be fetched, and never for anything else.
//!
//! **Only on those answers.** The engine says so in its own words: `error from registry:
//! retry-after:` and the wait the registry asked for; `failed to resolve reference` and a
//! reference carrying its digest; or `failed to do request:`, or `unexpected status from`
//! and an error of the registry's own server, for the address of a manifest named by its
//! digest, in a repository the same run names by a reference carrying its digest. Those
//! are the failures where running the same command a little later is what an operator
//! would do: a digest names one image for good, so a registry that cannot be reached for
//! it now may well answer a moment later. An image named by its tag is fetched through
//! manifests named by their digests too, so only the repository the run names by a digest
//! decides it. A layer whose download was cut off names no image, so it counts only where
//! every image the run names is pinned by its digest: `failed to copy:` and what cut it off,
//! or `short read:`. The engine says `failed to copy:` of a full disk too, so what cuts a
//! download off is listed. Every other failure is handed back the first time: running again
//! a command that failed for another reason only delays the report.
//!
//! **A bounded number of times, said as it waits.** For the rate limit, three more runs at
//! most, after [`WAITS`] or the longer wait the registry named, never longer than
//! [`LONGEST`]; where the registry is still refusing after the last, the run is refused as
//! `LIFE-16`, naming the engine's line. For a digest, three more runs at most, after
//! [`FETCHING`]; where it is still not fetched after the last, the last run is what the
//! command came to, so the engine's own account reaches whoever reports it. Each wait is
//! said before it starts. A one-off run of an image the core names itself, and a volume's
//! copy through one, is made again under the same rules, in [`fetched`].

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use crate::error::codes::life::PULL_THROTTLED;
use crate::error::{Diagnose, Problem};
use crate::ports::Narrator;
use crate::ports::process::{Failure, Output};
use crate::ports::registry::familiar;

mod once;
pub use once::{Fetching, GivenUp};
pub(crate) use once::{fetched, one_off};

/// What the container engine writes before the wait a registry that refused an image for
/// its rate limit asks for.
const RATE_LIMITED: &str = "error from registry: retry-after:";

/// What the container engine writes before the quoted reference of an image it could not
/// resolve at its registry.
const UNRESOLVED: &str = "failed to resolve reference \"";

/// What a reference pinned by its digest carries.
const DIGEST: &str = "@sha256:";

/// What the container engine writes before the method and quoted address of a request to a
/// registry that failed on the way.
const REQUESTED: &str = "failed to do request: ";

/// What the container engine writes before the method and address of a request to a registry
/// that was answered with a status it did not expect, the status after the address.
const ANSWERED: &str = "unexpected status from ";

/// What each status a server answers its own failure with starts with.
const SERVER_ERROR: char = '5';

/// What the container engine writes before why it stopped copying a layer it was fetching,
/// or writing one to its disk.
const COPYING: &str = "failed to copy: ";

/// What the container engine writes where a registry ended a layer before its last byte.
const SHORT_READ: &str = "short read: ";

/// What the container engine writes, where it was copying a layer, before why it could not
/// ask the registry for the rest of it.
const REOPENED: &str = "httpReadSeeker: failed open: ";

/// What each way a connection to a registry ends in the middle of a layer starts with.
const SEVERED: [&str; 4] = [
    "read tcp ",
    "unexpected EOF",
    "http2: server sent ",
    "http2: client connection lost",
];

/// What an HTTP/2 stream that ended in an error starts with, and what ends the words of one
/// the other side ended.
const STREAM: (&str, &str) = ("stream error: ", "received from peer");

/// What the container engine writes before the reference of an image Compose fetches.
const FETCHED: &str = "Image ";

/// What the container engine writes before a reference it names: as Compose fetches an
/// image, and as a run looks for one.
const NAMING: [&str; 2] = [FETCHED, "Unable to find image '"];

/// What the address of a registry carries before its host.
const SCHEME: &str = "://";

/// What the address of a registry's API carries between its host and an image's repository.
const API: &str = "/v2/";

/// What the address of a manifest named by its digest carries after its repository, both
/// as `sha256:` and as the `sha256-` tag a digest's referrers are listed under.
const MANIFEST: &str = "/manifests/sha256";

/// What the container engine quotes a reference or an address in.
const QUOTES: [char; 2] = ['"', '\''];

/// How long before each run again of a command whose image pinned by its digest could not
/// be fetched: a moment first, each after it doubling.
const FETCHING: [Duration; 3] = [
    Duration::from_secs(10),
    Duration::from_secs(20),
    Duration::from_secs(40),
];

/// How long before each run again, where the registry asks for no longer: a registry's
/// limit is counted over a minute or more, so the first wait is half a minute and each
/// after it doubles.
pub(crate) const WAITS: [Duration; 3] = [
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(120),
];

/// The longest a registry's own word holds a command back before one run again.
pub(crate) const LONGEST: Duration = Duration::from_secs(300);

/// Every run a command the rate limit holds back gets: the first, and one after each of
/// [`WAITS`].
const TRIES: usize = WAITS.len() + 1;

/// Every run a command whose image pinned by its digest is not fetched gets: the first, and
/// one after each of [`FETCHING`].
const FETCHES: usize = FETCHING.len() + 1;

/// Each unit the container engine writes a wait in, with how many seconds it is.
const UNITS: [(&str, f64); 7] = [
    ("ns", 1e-9),
    ("µs", 1e-6),
    ("us", 1e-6),
    ("ms", 1e-3),
    ("s", 1.0),
    ("m", 60.0),
    ("h", 3600.0),
];

/// What runs the command once: the same command each time it is called.
pub(crate) type Running<'a> = dyn Fn() -> Pin<Box<dyn Future<Output = Result<Output, Failure>> + Send + 'a>>
    + Send
    + Sync
    + 'a;

/// Why a command run here came to no output.
#[derive(Debug)]
pub(crate) enum Unrun {
    /// The program could not be run at all.
    Program(Failure),
    /// A registry still refused an image for its rate limit after the last run, said as
    /// `LIFE-16`.
    Throttled(Box<Problem>),
}

impl Unrun {
    /// The problem a surface renders for it.
    pub(crate) fn problem(&self) -> Problem {
        match self {
            Self::Program(failed) => failed.problem(),
            Self::Throttled(problem) => (**problem).clone(),
        }
    }
}

impl std::fmt::Display for Unrun {
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Program(failed) => write!(into, "{failed}"),
            Self::Throttled(problem) => write!(into, "{} ({})", problem.summary, problem.code),
        }
    }
}

/// What `running` came to, run again while the engine says a registry refused an image
/// for its rate limit, after each of [`WAITS`] or the longer wait the registry asked for up
/// to [`LONGEST`], and while it says an image pinned by its digest could not be fetched,
/// after each of [`FETCHING`]; each wait said to `narrator` first.
///
/// # Errors
///
/// Where the program could not be run at all, and where the registry still refused for its
/// rate limit after the last run.
pub(crate) async fn ran(narrator: &dyn Narrator, running: &Running<'_>) -> Result<Output, Unrun> {
    let mut tries = Tries::all();
    loop {
        let output = running().await.map_err(Unrun::Program)?;
        let again = tries.another(narrator, &output).await;
        if !again.map_err(Unrun::Throttled)? {
            return Ok(output);
        }
    }
}

/// The waits a run has left before each run again.
struct Tries {
    /// Those after a registry refused an image for its rate limit.
    limited: &'static [Duration],
    /// Those after an image pinned by its digest could not be fetched.
    unfetched: &'static [Duration],
    /// How many times a registry refused an image for its rate limit.
    refused: usize,
}

impl Tries {
    /// Every wait, before a first run.
    const fn all() -> Self {
        Self {
            limited: &WAITS,
            unfetched: &FETCHING,
            refused: 0,
        }
    }

    /// No wait, where a registry refused the image `refused` times before.
    const fn after(refused: usize) -> Self {
        Self {
            limited: &[],
            unfetched: &[],
            refused,
        }
    }

    /// Whether what came to `output` is to run again, having said the wait before it to
    /// `narrator` and waited; `output` is what it came to otherwise.
    ///
    /// # Errors
    ///
    /// The refusal for the rate limit, where a registry still refused and no wait is left.
    async fn another(
        &mut self,
        narrator: &dyn Narrator,
        output: &Output,
    ) -> Result<bool, Box<Problem>> {
        let wait = if let Some((said, asked)) = limited_by(output) {
            self.refused += 1;
            let Some((step, left)) = self.limited.split_first() else {
                return Err(Box::new(spent(said, self.refused)));
            };
            self.limited = left;
            let wait = (*step).max(asked.min(LONGEST));
            narrator
                .say(&format!(
                    "A registry refused an image for its rate limit, so lemonfiber waits {} s \
                     and tries again ({} of {TRIES})",
                    wait.as_secs(),
                    TRIES - left.len()
                ))
                .await;
            wait
        } else if unfetched_by(output) {
            let Some((wait, left)) = self.unfetched.split_first() else {
                return Ok(false);
            };
            self.unfetched = left;
            narrator
                .say(&format!(
                    "lemonfiber could not fetch an image pinned by its digest, so it waits {} s \
                     and tries again ({} of {FETCHES})",
                    wait.as_secs(),
                    FETCHES - left.len()
                ))
                .await;
            *wait
        } else {
            return Ok(false);
        };
        tokio::time::sleep(wait).await;
        Ok(true)
    }
}

/// Whether `line` is one [`ran`] reads to decide whether to run a command again: one naming
/// the rate limit, an image, a reference carrying its digest, a request to a registry that
/// failed, or a layer that was not copied.
pub(crate) fn decides(line: &str) -> bool {
    image(line).is_some()
        || [
            RATE_LIMITED,
            DIGEST,
            REQUESTED,
            ANSWERED,
            COPYING,
            SHORT_READ,
        ]
        .iter()
        .any(|said| line.contains(said))
}

/// Whether `output` failed and the engine says it could not fetch an image pinned by its
/// digest, or that a layer was cut off while every image it names is pinned so.
fn unfetched_by(output: &Output) -> bool {
    let printed = [&*output.stderr, &*output.stdout].join("\n");
    !output.succeeded() && (pinned(&printed) || cut_off(&printed))
}

/// Whether `printed` says a layer's download was cut off, and names images that are each
/// pinned by their digest: the engine names no image where it says so.
fn cut_off(printed: &str) -> bool {
    let mut images = printed.lines().filter_map(image).peekable();
    images.peek().is_some()
        && images.all(|reference| reference.contains(DIGEST))
        && (printed.contains(SHORT_READ) || printed.split(COPYING).skip(1).any(severed))
}

/// Whether `after`, what the engine wrote of why it stopped copying a layer, is that the
/// registry's connection failed, that the registry ended it, or that the rest could not be
/// asked for: the request failed on the way, or the registry's server failed it.
fn severed(after: &str) -> bool {
    let why = after.lines().next().unwrap_or_default();
    let (ended, theirs) = STREAM;
    SEVERED.iter().any(|said| why.starts_with(said))
        || (why.starts_with(ended) && why.contains(theirs))
        || why.strip_prefix(REOPENED).is_some_and(|asked| {
            asked.starts_with(REQUESTED)
                || asked
                    .strip_prefix(ANSWERED)
                    .is_some_and(|answered| failing(answered).is_some())
        })
}

/// The reference of the image `line` names, where it is one the engine names an image it
/// fetches in.
fn image(line: &str) -> Option<&str> {
    NAMING
        .iter()
        .find_map(|naming| line.trim_start().strip_prefix(naming))?
        .split(|c: char| c.is_whitespace() || QUOTES.contains(&c))
        .next()
}

/// Whether `printed` says the engine could not fetch an image pinned by its digest: could
/// not resolve a reference carrying its digest, or failed a request for a manifest named by
/// its digest in a repository `printed` names by a reference carrying its digest.
fn pinned(printed: &str) -> bool {
    let unresolved = printed.split(UNRESOLVED).skip(1).any(|after| {
        after
            .split('"')
            .next()
            .is_some_and(|reference| reference.contains(DIGEST))
    });
    unresolved
        || printed
            .split(REQUESTED)
            .skip(1)
            .filter_map(|after| after.split('"').nth(1))
            .chain(printed.split(ANSWERED).skip(1).filter_map(failing))
            .filter_map(manifest)
            .any(|repository| {
                by_digest(printed).any(|named| familiar(named) == familiar(&repository))
            })
}

/// The address of the request `after` starts with, where the registry's server answered it
/// with an error of its own; nothing where it answered anything else.
fn failing(after: &str) -> Option<&str> {
    let mut words = after.split_whitespace();
    let address = words.find(|word| word.contains(SCHEME))?;
    words.next()?.starts_with(SERVER_ERROR).then_some(address)
}

/// The repository, with its registry's host, whose manifest named by its digest a failed
/// request to `address` asked for; nothing where it asked for anything else.
fn manifest(address: &str) -> Option<String> {
    let (_, located) = address.split_once(SCHEME)?;
    let (host, path) = located.split_once(API)?;
    let (repository, _) = path.split_once(MANIFEST)?;
    Some(format!("{host}/{repository}"))
}

/// The repository of each reference carrying its digest `printed` names.
fn by_digest(printed: &str) -> impl Iterator<Item = &str> {
    printed
        .split(|c: char| c.is_whitespace() || QUOTES.contains(&c))
        .filter(|word| word.contains(DIGEST))
        .map(crate::fence::repository)
}

/// The line of `output` the engine said a registry refused an image for its rate limit in,
/// with the wait it asked for, where `output` failed and the engine says one did; no wait
/// where it named one in no unit of [`UNITS`].
fn limited_by(output: &Output) -> Option<(&str, Duration)> {
    if output.succeeded() {
        return None;
    }
    let said = line(output)?;
    throttled(said).map(|asked| (said, asked))
}

/// The wait a registry that refused an image for its rate limit in `printed` asked for,
/// nothing where none refused one, and no wait where it named one in no unit of [`UNITS`].
pub(crate) fn throttled(printed: &str) -> Option<Duration> {
    let (_, after) = printed.split_once(RATE_LIMITED)?;
    Some(wait(after.trim_start()).unwrap_or(Duration::ZERO))
}

/// The wait `said` starts with, written as the container engine writes one: amounts each
/// followed by its unit, as `1m30s` or `871.419µs`.
fn wait(said: &str) -> Option<Duration> {
    let mut rest = said.split([',', ' ', '"', '\\']).next()?;
    let mut seconds = 0.0;
    while !rest.is_empty() {
        let (amount, after) =
            rest.split_at(rest.find(|c: char| !(c.is_ascii_digit() || c == '.'))?);
        let (unit, next) = after.split_at(
            after
                .find(|c: char| c.is_ascii_digit())
                .unwrap_or(after.len()),
        );
        let each = UNITS.iter().find(|(named, _)| *named == unit)?.1;
        seconds += amount.parse::<f64>().ok()? * each;
        rest = next;
    }
    Duration::try_from_secs_f64(seconds).ok()
}

/// The line of `output` the engine said the rate limit in.
fn line(output: &Output) -> Option<&str> {
    output
        .stderr
        .lines()
        .chain(output.stdout.lines())
        .find(|line| line.contains(RATE_LIMITED))
        .map(str::trim)
}

/// The refusal of a run the registry still refused after its last try, the last of
/// `refused` times, naming the engine's line `said`.
fn spent(said: &str, refused: usize) -> Problem {
    let times = match refused {
        1 => "once".to_owned(),
        more => format!("{more} times"),
    };
    Problem::declared(
        PULL_THROTTLED,
        format!(
            "A registry refused an image for its rate limit {times}, so nothing more was started"
        ),
    )
    .with_detail(said.to_owned())
}

#[cfg(test)]
mod tests;
