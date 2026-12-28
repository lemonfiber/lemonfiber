//! The contract's examples, written by running every read, every action and every
//! route beside them against the core's fixture fakes, and keeping what each answered,
//! the release record an answer carries and the settings that only open hosts cut to a
//! fixed few.
//!
//! Every world has a stopped clock, randomness that cycles, and a directory of its own
//! that every answer names by one stand-in path, so what is written is the same on
//! every machine and on every run.

mod acted;
mod asked;
mod authoring;
mod automating;
mod beside;
mod caller;
mod coded;
mod companion;
mod devices;
mod disk;
mod house;
mod opening;
mod record;
mod standing;
mod surface;
mod surfacing;
mod terminal;
mod world;

use std::fs::File;
use std::path::Path;

use lemonfiber_api::contract::example::{Acted, Examples};
use serde_json::{Map, Value};

use crate::world::World;

/// Why nothing was gathered where no runtime could be built to gather in.
const NO_RUNTIME: &str = "no runtime could be built to gather the examples in";

/// Why nothing was gathered where the thread to gather in did not start, or stopped short.
const NO_THREAD: &str = "the thread the examples are gathered in stopped short";

/// The stack [`gathered`] runs every command on, in bytes. An unoptimised build measuring
/// coverage takes more than the 2 MiB a test's own thread has; no thread of the program is
/// given this much, so what a command takes in a release build is held by
/// [`gathered_within`] at [`HELD`].
const GATHERING: usize = 8 * 1024 * 1024;

/// The stack every command fits in a release build, in bytes. The least the program gives
/// one is the main thread's 1 MiB on Windows; a thread serving `lemonfiber ui` has 2 MiB.
pub const HELD: usize = 512 * 1024;

/// Every example a run against the fakes answered with.
///
/// # Errors
///
/// Each step of the run that stopped short and each command that answered with a
/// problem or with what does not read as JSON, so that no example goes missing unseen.
pub fn gathered() -> Result<Examples, Vec<String>> {
    gathered_within(GATHERING)
}

/// [`gathered`], with every command run on a thread whose stack is `stack` bytes. A command
/// that takes more overflows it, which ends the process.
///
/// # Errors
///
/// As [`gathered`].
pub fn gathered_within(stack: usize) -> Result<Examples, Vec<String>> {
    std::thread::Builder::new()
        .stack_size(stack)
        .spawn(gathering)
        .and_then(|thread| thread.join().map_err(|_| std::io::ErrorKind::Other.into()))
        .unwrap_or(Err(vec![NO_THREAD.to_owned()]))
}

/// What [`gathered_within`] runs on its thread.
fn gathering() -> Result<Examples, Vec<String>> {
    let _alone = std::fs::create_dir_all(world::ROOT)
        .and_then(|()| File::create(Path::new(world::ROOT).with_extension("lock")))
        .and_then(|held| held.lock().map(|()| held));
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .map_or(Err(vec![NO_RUNTIME.to_owned()]), |runtime| {
            runtime.block_on(gather())
        })
}

/// The reads first, so a kind a read answers is exemplified by that read, then the
/// routes beside them, then the actions and what their work came to.
async fn gather() -> Result<Examples, Vec<String>> {
    let mut seen = Seen::default();
    let steps = [
        ("the reads", asked::every(&mut seen).await),
        ("the routes beside them", beside::every(&mut seen).await),
        ("the devices", devices::every(&mut seen).await),
        ("the metadata imported", devices::imported(&mut seen).await),
        ("the codes", coded::every(&mut seen).await),
        ("the actions", acted::every(&mut seen).await),
        ("the authoring questions", authoring::every(&mut seen).await),
        ("the terminal", terminal::every(&mut seen).await),
        ("the standing", standing::every(&mut seen).await),
        ("the caller", caller::every(&mut seen).await),
        ("the surfacing", surfacing::every(&mut seen).await),
    ];
    finished(seen, &steps)
}

/// What `seen` kept, or what kept any example from being kept: each fault it met, and
/// each of `steps` that stopped short.
fn finished(mut seen: Seen, steps: &[(&str, Option<()>)]) -> Result<Examples, Vec<String>> {
    seen.faults.extend(
        steps
            .iter()
            .filter(|(_, done)| done.is_none())
            .map(|(step, _)| format!("{step} stopped short")),
    );
    if seen.faults.is_empty() {
        Ok(seen.examples)
    } else {
        Err(seen.faults)
    }
}

/// What gathering has kept so far.
#[derive(Default)]
pub(crate) struct Seen {
    /// The first envelope of each kind, and each action as it was taken.
    examples: Examples,
    /// What kept an example from being kept.
    faults: Vec<String>,
}

impl Seen {
    /// Each of `envelopes` kept as its kind's example, where that kind has none yet.
    pub(crate) fn answered(&mut self, envelopes: impl IntoIterator<Item = Value>) {
        for mut envelope in envelopes {
            record::abridged(&mut envelope);
            opening::abridged(&mut envelope);
            let kind = envelope
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            self.examples.kinds.entry(kind).or_insert(envelope);
        }
    }

    /// What a command `answered` as its kind's example, where that kind has none yet, or
    /// why it is none kept as a fault.
    pub(crate) fn dispatched<E: std::fmt::Debug>(
        &mut self,
        world: &World,
        answered: Result<Option<String>, E>,
    ) {
        let named = world.root().display();
        match answered.map(|said| world.read(said)) {
            Ok(Some(envelope)) => self.answered([envelope]),
            Ok(None) => self
                .faults
                .push(format!("{named} answered what does not read as JSON")),
            Err(problem) => self.faults.push(format!("{named} answered {problem:?}")),
        }
    }

    /// `action` as it was sent with `arguments` and what it answered.
    pub(crate) fn acted(&mut self, action: &str, arguments: Map<String, Value>, answered: Value) {
        self.examples.actions.insert(
            action.to_owned(),
            Acted {
                arguments,
                answered,
            },
        );
    }
}

#[cfg(test)]
mod tests;
