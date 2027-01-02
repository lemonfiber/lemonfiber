//! A command the container engine runs again where a registry refused an image for its
//! rate limit or one pinned by its digest could not be fetched, and never for anything else.
//!
//! **Only on those answers.** Which they are is read out of the engine's own words in
//! [`passing`]. Every other failure is handed back the first time: running again a command
//! that failed for another reason only delays the report.
//!
//! **A bounded number of times, said as it waits.** For the rate limit, three more runs at
//! most, after [`WAITS`] or the longer wait the registry named, never longer than
//! [`LONGEST`]; where the registry is still refusing after the last, the run is refused as
//! `LIFE-16`, naming the engine's line. For a digest, three more runs at most, after
//! [`FETCHING`]; where it is still not fetched after the last, the last run is what the
//! command came to, so the engine's own account reaches whoever reports it, with how often it
//! was tried beneath it. Each wait is said before it starts. A one-off run of an image the
//! core names itself, and a volume's copy through one, is made again under the same rules, in
//! [`fetched`].

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use crate::error::codes::life::PULL_THROTTLED;
use crate::error::{Diagnose, Problem};
use crate::ports::Narrator;
use crate::ports::process::{Failure, Output};

mod once;
mod passing;
pub use once::{Fetching, GivenUp};
pub(crate) use once::{fetched, one_off};
pub(crate) use passing::decides;
use passing::{limited_by, unfetched_by};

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
    repeated(narrator, running, Output::clone).await
}

/// [`ran`], of a command that fetches the one image `image`, which is read as an image the
/// engine named: it may name none where it says why it could not fetch the one it was given.
///
/// # Errors
///
/// As [`ran`].
pub(crate) async fn ran_of(
    narrator: &dyn Narrator,
    image: &str,
    running: &Running<'_>,
) -> Result<Output, Unrun> {
    repeated(narrator, running, |output| once::naming(image, output)).await
}

/// What `running` came to, run again while what `read` makes of it says to.
///
/// # Errors
///
/// As [`ran`].
async fn repeated(
    narrator: &dyn Narrator,
    running: &Running<'_>,
    read: impl Fn(&Output) -> Output,
) -> Result<Output, Unrun> {
    let mut tries = Tries::all();
    loop {
        let mut output = running().await.map_err(Unrun::Program)?;
        let again = tries.another(narrator, &read(&output)).await;
        if again.map_err(Unrun::Throttled)? {
            continue;
        }
        if let Some(said) = tries.exhausted() {
            let account = if output.stderr.trim().is_empty() {
                &mut output.stdout
            } else {
                &mut output.stderr
            };
            *account = format!("{}\n{said}", account.trim_end());
        }
        return Ok(output);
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
    /// How many times an image pinned by its digest could not be fetched.
    missed: usize,
}

impl Tries {
    /// Every wait, before a first run.
    const fn all() -> Self {
        Self {
            limited: &WAITS,
            unfetched: &FETCHING,
            refused: 0,
            missed: 0,
        }
    }

    /// No wait, where a registry refused the image `refused` times before.
    const fn after(refused: usize) -> Self {
        Self {
            limited: &[],
            unfetched: &[],
            refused,
            missed: 0,
        }
    }

    /// How often an image pinned by its digest was tried, where the last try failed to fetch
    /// it too.
    fn exhausted(&self) -> Option<String> {
        (self.missed == FETCHES).then(|| {
            format!("lemonfiber tried {FETCHES} times to fetch an image pinned by its digest")
        })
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
            self.missed += 1;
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
