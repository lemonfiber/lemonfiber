//! Whether the container engine failed for something that passes: a registry's rate limit, or
//! an image pinned by its digest that could not be fetched.
//!
//! The engine says so in its own words: `error from registry: retry-after:` and the wait the
//! registry asked for, or another of [`LIMITING`]; `failed to resolve reference` and a
//! reference carrying its digest; or `failed to do request:`, or `unexpected status from` and
//! an error of the registry's own server, for the address of a manifest or of the referrers
//! of one named by its digest, in a repository the same run names by a reference carrying its
//! digest. Those are the failures where running the same command a little later is what an operator
//! would do: a digest names one image for good, so a registry that cannot be reached for
//! it now may well answer a moment later. An image named by its tag is fetched through
//! manifests named by their digests too, so only the repository the run names by a digest
//! decides it. A layer whose download was cut off names no image, so it counts only where
//! every image the run names is pinned by its digest: `failed to copy:` and what cut it off,
//! or `short read:`. Any other request to a registry, one for the token a layer is asked for
//! with among them, counts on the same terms where its server failed it or it ended in one of
//! [`PASSING`]. The engine says `failed to copy:` of a full disk too, so what cuts a download
//! off is listed. Every other failure is a refusal.

use std::time::Duration;

use crate::ports::process::Output;
use crate::ports::registry::familiar;

/// What the container engine writes before the wait a registry that refused an image for
/// its rate limit asks for.
const RATE_LIMITED: &str = "error from registry: retry-after:";

/// Every way the container engine says a registry refused an image for its rate limit: with
/// the wait it asks for, the status it answered, the code a registry names it by, and the
/// words of the engine's default registry.
const LIMITING: [&str; 4] = [
    RATE_LIMITED,
    ": 429 Too Many Requests",
    "toomanyrequests: ",
    "pull rate limit",
];

/// What the wait a registry asks for follows.
const ASKED: &str = "retry-after:";

/// What the container engine writes before the quoted reference of an image it could not
/// resolve at its registry.
const UNRESOLVED: &str = "failed to resolve reference \"";

/// What a reference pinned by its digest carries.
const DIGEST: &str = "@sha256:";

/// What the container engine writes before the method and quoted address of a request to a
/// registry that failed on the way.
const REQUESTED: &str = "failed to do request: ";

/// What the container engine writes before the address of a request to a registry that was
/// answered with a status it did not expect, the status after the address.
const ANSWERED: [&str; 2] = ["unexpected status from ", "unexpected status code "];

/// What the container engine writes before a status it did not expect, naming no address.
const UNADDRESSED: &str = "received unexpected HTTP status: ";

/// What the container engine writes before the address of a request, over a secured
/// connection, that came to no answer, and what it writes between that address and why.
const UNANSWERED: ([&str; 3], &str) = (
    ["Get \"https://", "Head \"https://", "Post \"https://"],
    "\": ",
);

/// What a request to a registry ends in where the line to it, or the registry, faltered: each
/// a condition that passes by itself. A name that does not exist and a certificate that does
/// not hold are none.
const PASSING: [&str; 11] = [
    "TLS handshake timeout",
    "i/o timeout",
    "Client.Timeout exceeded",
    "context deadline exceeded",
    "connection timed out",
    "connection reset by peer",
    "connection refused",
    "unexpected EOF",
    "\": EOF",
    "Temporary failure in name resolution",
    "server misbehaving",
];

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
pub(super) const FETCHED: &str = "Image ";

/// What the container engine writes before a reference it names: as Compose fetches an
/// image, and as a run looks for one.
const NAMING: [&str; 2] = [FETCHED, "Unable to find image '"];

/// What the address of a registry carries before its host.
const SCHEME: &str = "://";

/// What the address of a registry's API carries between its host and an image's repository.
const API: &str = "/v2/";

/// What the address of a manifest named by its digest, or of its referrers, carries after
/// its repository: a manifest's both as `sha256:` and as the `sha256-` tag a digest's
/// referrers are listed under.
const MANIFEST: [&str; 2] = ["/manifests/sha256", "/referrers/sha256:"];

/// What the container engine quotes a reference or an address in.
const QUOTES: [char; 2] = ['"', '\''];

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

/// Whether `line` is one [`ran`](super::ran) reads to decide whether to run a command again:
/// one naming the rate limit, an image, a reference carrying its digest, the address of a
/// registry, a status one answered, or a layer that was not copied.
pub(crate) fn decides(line: &str) -> bool {
    image(line).is_some()
        || [DIGEST, SCHEME, UNADDRESSED, COPYING, SHORT_READ]
            .iter()
            .chain(&LIMITING)
            .any(|said| line.contains(said))
}

/// Whether `output` failed and the engine says it could not fetch an image pinned by its
/// digest, or that a layer was cut off or a request faltered while every image it names is
/// pinned so.
pub(super) fn unfetched_by(output: &Output) -> bool {
    let printed = [&*output.stderr, &*output.stdout].join("\n");
    !output.succeeded() && (pinned(&printed) || cut_off(&printed))
}

/// Whether `printed` says a layer's download was cut off or a request to a registry faltered,
/// and names images that are each pinned by their digest: the engine names no image where it
/// says so.
pub(super) fn cut_off(printed: &str) -> bool {
    let mut images = printed.lines().filter_map(image).peekable();
    images.peek().is_some()
        && images.all(|reference| reference.contains(DIGEST))
        && (printed.contains(SHORT_READ)
            || printed.split(COPYING).skip(1).any(severed)
            || faltered(printed))
}

/// Whether `printed` says a request to a registry was failed by the registry's server, or
/// came to no answer for one of [`PASSING`].
fn faltered(printed: &str) -> bool {
    let (methods, why) = UNANSWERED;
    statuses(printed).any(|answered| failing(answered).is_some())
        || printed
            .split(UNADDRESSED)
            .skip(1)
            .any(|status| status.starts_with(SERVER_ERROR))
        || printed.lines().any(|line| {
            methods
                .iter()
                .filter_map(|method| line.split_once(method))
                .filter_map(|(_, after)| after.find(why).and_then(|at| after.get(at..)))
                .any(|ended| PASSING.iter().any(|said| ended.contains(said)))
        })
}

/// What follows each of [`ANSWERED`] in `printed`.
fn statuses(printed: &str) -> impl Iterator<Item = &str> {
    ANSWERED
        .iter()
        .flat_map(|answered| printed.split(answered).skip(1))
}

/// Whether `after`, what the engine wrote of why it stopped copying a layer, is that the
/// registry's connection failed, that the registry ended it, or that the request for the rest
/// failed on the way.
fn severed(after: &str) -> bool {
    let why = after.lines().next().unwrap_or_default();
    let (ended, theirs) = STREAM;
    SEVERED.iter().any(|said| why.starts_with(said))
        || (why.starts_with(ended) && why.contains(theirs))
        || why
            .strip_prefix(REOPENED)
            .is_some_and(|asked| asked.starts_with(REQUESTED))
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
/// its digest, or for its referrers, in a repository `printed` names by a reference carrying
/// its digest.
pub(super) fn pinned(printed: &str) -> bool {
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
            .chain(statuses(printed).filter_map(failing))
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

/// The repository, with its registry's host, whose manifest named by its digest, or the
/// referrers of one, a failed request to `address` asked for; nothing where it asked for
/// anything else.
fn manifest(address: &str) -> Option<String> {
    let (_, located) = address.split_once(SCHEME)?;
    let (host, path) = located.split_once(API)?;
    let (repository, _) = MANIFEST.iter().find_map(|named| path.split_once(named))?;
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
pub(super) fn limited_by(output: &Output) -> Option<(&str, Duration)> {
    if output.succeeded() {
        return None;
    }
    output
        .stderr
        .lines()
        .chain(output.stdout.lines())
        .find_map(|line| throttled(line).map(|asked| (line.trim(), asked)))
}

/// The wait a registry that refused an image for its rate limit in `printed` asked for,
/// nothing where none refused one, and no wait where it named one in no unit of [`UNITS`].
pub(super) fn throttled(printed: &str) -> Option<Duration> {
    LIMITING.iter().find(|said| printed.contains(*said))?;
    let asked = printed.split_once(ASKED);
    Some(
        asked
            .and_then(|(_, after)| wait(after.trim_start()))
            .unwrap_or(Duration::ZERO),
    )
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
