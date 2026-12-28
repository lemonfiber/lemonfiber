//! A one-off run of an image the core names itself, made again where the engine could not
//! fetch that image, as a command is.
//!
//! The engine names no image where it says why it could not fetch the one a run asked for, so
//! the image the core names is read as the only one the engine named. Only a run no container
//! was created for is made again. Once the last try for an image failed, the act it was made
//! in makes each later run of that image once and waits for nothing.

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::{Tries, FETCHED};
use crate::error::Problem;
use crate::ports::process::Output;
use crate::ports::program::{Program, Ran, Run, Unran};
use crate::ports::Narrator;

/// What a one-off run whose image may be fetched is made again with.
#[derive(Clone, Copy)]
pub struct Fetching<'a> {
    /// Where each wait is said before it starts.
    pub(crate) narrator: &'a dyn Narrator,
    /// The images the act making the run waits for no more.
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
    /// The tries a run of `image` has: every one, or none after the first where its last try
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

    /// `refused`, a refusal over a run that could not be made, with the rate limit an image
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
    let Some(Fetching { narrator, given_up }) = fetching else {
        return program.run(run).await;
    };
    let mut tries = given_up.tries(&run.image);
    loop {
        let reason = match program.run(run).await {
            Err(Unran::Unfetched { reason }) => reason,
            other => return other,
        };
        let limited = match tries.another(narrator, &said(&run.image, &reason)).await {
            Ok(true) => continue,
            Ok(false) => None,
            Err(limited) => Some(*limited),
        };
        given_up.keep(&run.image, tries.refused, limited);
        return Err(Unran::Unfetched { reason });
    }
}

/// `reason`, why the engine could not fetch `image`, as a command naming that image alone
/// prints it.
fn said(image: &str, reason: &str) -> Output {
    Output {
        status: Some(1),
        stdout: format!("{FETCHED}{image}"),
        stderr: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests;
