//! What the core asks the engine to do with one image it names itself, a one-off run or a
//! volume's copy, asked again where the engine could not fetch that image, as a command is.
//!
//! The engine names no image where it says why it could not fetch the one it was asked for,
//! so the image the core names is read as the only one the engine named. Only what no
//! container was created for is asked again. Once the last try for an image failed, the act
//! it was asked in asks each later thing of that image once and waits for nothing.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Mutex;

use super::Tries;
use super::passing::FETCHED;
use crate::error::Problem;
use crate::ports::Narrator;
use crate::ports::process::Output;
use crate::ports::program::{Program, Ran, Run, Unran};

/// What the engine is asked again with where it may fetch the image it is asked to use.
#[derive(Clone, Copy)]
pub struct Fetching<'a> {
    /// Where each wait is said before it starts.
    pub(crate) narrator: &'a dyn Narrator,
    /// The images the act asking it waits for no more.
    pub(crate) given_up: &'a GivenUp,
}

/// Each image whose last try failed in one act, with what its registry said of its rate limit.
#[derive(Debug, Default)]
pub struct GivenUp(Mutex<BTreeMap<String, Spent>>);

/// What the tries for one image came to.
#[derive(Debug, Clone)]
struct Spent {
    /// How many times its registry refused it for its rate limit.
    refused: usize,
    /// The refusal for that rate limit, where the last try ended in it.
    limited: Option<Problem>,
}

impl GivenUp {
    /// The tries what asks for `image` has: every one, or none after the first where its last try
    /// failed already.
    fn tries(&self, image: &str) -> Tries {
        self.0
            .lock()
            .ok()
            .and_then(|held| held.get(image).map(|spent| spent.refused))
            .map_or_else(Tries::all, Tries::after)
    }

    /// Keep that the last try for `image` failed, after its registry refused it `refused`
    /// times for its rate limit, `limited` where that is what the last try ended in.
    fn keep(&self, image: &str, refused: usize, limited: Option<Problem>) {
        if let Ok(mut held) = self.0.lock() {
            held.insert(image.to_owned(), Spent { refused, limited });
        }
    }

    /// `refused`, a refusal over what the engine was not able to do, with the rate limit an image
    /// was refused for beneath it, where one was.
    pub(crate) fn beneath(&self, refused: Problem) -> Problem {
        let limited = self
            .0
            .lock()
            .ok()
            .and_then(|held| held.values().find_map(|spent| spent.limited.clone()));
        match limited {
            Some(limited) => refused.caused_by(limited),
            None => refused,
        }
    }
}

/// What `program` came to making `run`, made again as `fetching` allows while the engine says
/// it could not fetch the run's image for its registry's rate limit, or could not fetch it
/// though it is pinned by its digest; made once where `fetching` is nothing.
///
/// # Errors
///
/// What the last try came to, in the engine's words.
pub(crate) async fn one_off(
    program: &dyn Program,
    fetching: Option<Fetching<'_>>,
    run: &Run,
) -> Result<Ran, Unran> {
    let unfetched = |unran: &Unran| match unran {
        Unran::Unfetched { reason } => Some(reason.clone()),
        _ => None,
    };
    fetched(fetching, &run.image, || program.run(run), unfetched).await
}

/// What `asked` came to, asked again as `fetching` allows while the engine says it could not
/// fetch `image`, in the words `unfetched` reads out of the refusal; asked once where
/// `fetching` is nothing.
///
/// # Errors
///
/// What the last try came to.
pub(crate) async fn fetched<T, E, Asked>(
    fetching: Option<Fetching<'_>>,
    image: &str,
    asked: impl Fn() -> Asked,
    unfetched: impl Fn(&E) -> Option<String>,
) -> Result<T, E>
where
    Asked: Future<Output = Result<T, E>>,
{
    let Some(Fetching { narrator, given_up }) = fetching else {
        return asked().await;
    };
    let mut tries = given_up.tries(image);
    loop {
        let refused = match asked().await {
            Err(refused) => refused,
            done => return done,
        };
        let Some(reason) = unfetched(&refused) else {
            return Err(refused);
        };
        let refusing = Output {
            status: Some(1),
            stdout: String::new(),
            stderr: reason,
        };
        let limited = match tries.another(narrator, &naming(image, &refusing)).await {
            Ok(true) => continue,
            Ok(false) => None,
            Err(limited) => Some(*limited),
        };
        if let Some(said) = tries.exhausted() {
            narrator.say(&said).await;
        }
        given_up.keep(image, tries.refused, limited);
        return Err(refused);
    }
}

/// `output`, of what fetches `image` and nothing else, as a command naming that image prints
/// it.
pub(super) fn naming(image: &str, output: &Output) -> Output {
    Output {
        stdout: format!("{FETCHED}{image}\n{}", output.stdout),
        ..output.clone()
    }
}

#[cfg(test)]
mod tests;
