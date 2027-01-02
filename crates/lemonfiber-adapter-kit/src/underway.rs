//! Operations an adapter carries out whether or not whoever asked still waits.
//!
//! An operation runs to its end, so what the upstream answered is known and a refusal is
//! counted, for at most [`AT_MOST`]: past that it is dropped and the adapter's log says so. One
//! that answers with something held open for its asker alone, those of [`ENDS_WITH_ITS_ASKER`],
//! ends when the asker goes.
//!
//! The same thing asked again while an operation of [`MAKES`] still makes it waits for that one
//! and takes its answer, so nothing is made twice; where that one failed, it is carried out. One
//! of [`ASKS_ITSELF`] waits too and is always carried out.

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::future::Future;
use std::hash::BuildHasher as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lemonfiber_contract::Refusal;
use lemonfiber_contract::wire::{Answer, Kind};
use tokio::sync::OwnedMutexGuard;

use crate::log;

/// How long an operation is carried out, whoever waits for it.
pub(crate) const AT_MOST: Duration = Duration::from_secs(3 * 60);

/// Each operation that makes something its upstream may hold twice, by its capability.
const MAKES: &[(&str, &str)] = &[
    ("books.curate", "request"),
    ("identity.source", "create_admin"),
    ("indexer.pull", "add_aggregator"),
    ("indexer.search", "add_aggregator"),
    ("indexer.search", "add_indexer"),
    ("indexer.search", "add_proxy"),
    ("indexer.search", "register_application"),
    ("library.curate", "carry"),
    ("library.curate", "events"),
    ("library.curate", "grab"),
    ("library.curate", "register_download_client"),
    ("library.curate", "register_root_folder"),
    ("library.curate", "request"),
    ("media.serve", "events"),
    ("media.serve", "mint"),
    ("metrics.render", "provision"),
    ("music.curate", "request"),
    ("owner.claim", "claim"),
    ("request.intake", "add_fulfilment_target"),
    ("request.intake", "establish"),
    ("status.watch", "provision"),
    ("status.watch", "provision_all"),
];

/// Each operation that makes something for somebody its content does not always name, by its
/// capability: the upstream says to each what became of it.
const ASKS_ITSELF: &[(&str, &str)] = &[("request.intake", "ask")];

/// Each operation whose answer is of use to its asker alone and holds something open until then,
/// by its capability.
const ENDS_WITH_ITS_ASKER: &[(&str, &str)] = &[("indexer.proxy", "solve"), ("media.serve", "tune")];

/// Why an operation the adapter stopped at is refused.
const STOPPED: &str = "the adapter stopped at it before it could answer";

/// Why an operation dropped after [`AT_MOST`] is refused.
const DROPPED: &str = "the adapter dropped it, since it did not end in time";

/// What one operation is asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asked<'a> {
    /// The capability.
    pub(crate) capability: &'a str,
    /// Its operation.
    pub(crate) operation: &'a str,
    /// What it is asked with.
    pub(crate) body: &'a [u8],
}

impl Asked<'_> {
    fn is_among(self, operations: &[(&str, &str)]) -> bool {
        operations.contains(&(self.capability, self.operation))
    }
}

/// The answer the one carrying it out came to, for those that waited for it.
type Slot = Arc<tokio::sync::Mutex<Option<Answer>>>;

/// What is being made now.
#[derive(Debug, Clone, Default)]
pub(crate) struct Underway {
    making: Arc<Mutex<HashMap<u64, Slot>>>,
    marks: RandomState,
}

impl Underway {
    /// What `answering` comes to, carried out as what is `asked` for calls for.
    pub(crate) async fn carried_out(
        &self,
        asked: Asked<'_>,
        answering: impl Future<Output = Result<Answer, Refusal>> + Send + 'static,
    ) -> Result<Answer, Refusal> {
        if asked.is_among(ENDS_WITH_ITS_ASKER) {
            return answering.await;
        }
        let bounded = bounded(named(asked), answering);
        let is_shared = asked.is_among(MAKES);
        if !is_shared && !asked.is_among(ASKS_ITSELF) {
            return to_its_end(bounded).await;
        }
        let mark = self
            .marks
            .hash_one((asked.capability, asked.operation, asked.body));
        let slot = Arc::clone(self.making().entry(mark).or_default());
        let held = slot.lock_owned().await;
        if let Some(made) = held.as_ref() {
            return Ok(made.clone());
        }
        let making = Making {
            underway: self.clone(),
            mark,
            held,
            is_shared,
        };
        to_its_end(making.kept(bounded)).await
    }

    fn making(&self) -> MutexGuard<'_, HashMap<u64, Slot>> {
        self.making.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One thing being made.
struct Making {
    underway: Underway,
    mark: u64,
    held: OwnedMutexGuard<Option<Answer>>,
    /// Whether those that wait for it take its answer.
    is_shared: bool,
}

impl Making {
    /// What `answering` comes to, kept for those that wait for it where it was made.
    async fn kept(
        mut self,
        answering: impl Future<Output = Result<Answer, Refusal>> + Send,
    ) -> Result<Answer, Refusal> {
        let answer = answering.await;
        if self.is_shared {
            *self.held = answer.as_ref().ok().cloned();
        }
        answer
    }
}

/// The map holds one and whoever makes it another: any more are waiting.
const HELD_WITH_NOBODY_WAITING: usize = 2;

impl Drop for Making {
    fn drop(&mut self) {
        let mut making = self.underway.making();
        let is_over = self.held.is_some()
            || making
                .get(&self.mark)
                .is_some_and(|slot| Arc::strong_count(slot) <= HELD_WITH_NOBODY_WAITING);
        if is_over {
            making.remove(&self.mark);
        }
    }
}

/// `answering`, run on where whoever asked goes away.
async fn to_its_end(
    answering: impl Future<Output = Result<Answer, Refusal>> + Send + 'static,
) -> Result<Answer, Refusal> {
    tokio::spawn(answering)
        .await
        .unwrap_or_else(|_| Err(Refusal::new(Kind::Refused, STOPPED)))
}

/// `answering`, dropped where it did not end within [`AT_MOST`], which the log says of `named`.
async fn bounded(
    named: String,
    answering: impl Future<Output = Result<Answer, Refusal>> + Send,
) -> Result<Answer, Refusal> {
    tokio::time::timeout(AT_MOST, answering)
        .await
        .unwrap_or_else(|_| {
            log::told(&dropped(&named));
            Err(Refusal::new(Kind::Refused, DROPPED))
        })
}

/// What the log says of the operation `named`, dropped.
fn dropped(named: &str) -> String {
    format!(
        "{named} was dropped: it did not end within {} seconds",
        AT_MOST.as_secs()
    )
}

/// `asked` as the log names it, which is never what it was asked with.
fn named(asked: Asked<'_>) -> String {
    format!("{} {}", asked.capability, asked.operation)
}

#[cfg(test)]
mod tests;
