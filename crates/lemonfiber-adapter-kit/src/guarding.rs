//! What an adapter says of an operation a secret crosses in: words of its own alone.
//!
//! The upstream may repeat what it was sent, escaped, encoded or cut short, so nothing is looked
//! for in what it said: whatever is not known to be the adapter's own is left out. An adapter
//! says why in a sentence written into it ([`own`]), or made of parts that repeat none of it
//! ([`sentence`]), and nothing else gets out by itself. That a
//! reason was left out is in the adapter's log, by its operation and never with the reason.

use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use lemonfiber_contract::wire::{Answer, Kind, UNREPEATED};
use lemonfiber_contract::Refusal;
use lemonfiber_ports::service::Failure;

mod naming;
mod sentence;

pub use sentence::{sentence, Part};

/// How many reasons were left out since the adapter started.
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);

/// What the adapter may say in a refusal of an operation.
#[derive(Default)]
struct Sayable {
    /// What it said in its own words since the operation began.
    words: Mutex<HashSet<String>>,
    /// Each name, host and folder the operation was asked with.
    names: HashSet<String>,
}

tokio::task_local! {
    /// What the operation under way may say.
    static SAID: Arc<Sayable>;
}

/// `answering`, for `operation` of `capability`, which a secret may cross in: a refusal of it holds
/// nothing but the adapter's own words, and names out of `asked`, what it is asked with.
pub(crate) async fn guarded(
    operation: &str,
    asked: &[u8],
    answering: impl Future<Output = Result<Answer, Refusal>>,
) -> Result<Answer, Refusal> {
    let sayable = Sayable {
        names: naming::names(asked),
        ..Sayable::default()
    };
    SAID.scope(Arc::new(sayable), async {
        answering.await.map_err(|refusal| {
            let refusal = if is_own(&refusal) {
                refusal
            } else {
                refusal.without_its_words(operation)
            };
            refusal.in_its_own_words()
        })
    })
    .await
}

/// `work`, which says what it says in the adapter's own words for the operation under way.
pub(crate) fn continued<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let said = SAID.try_with(Arc::clone).ok();
    async move {
        match said {
            Some(said) => SAID.scope(said, work).await,
            None => work.await,
        }
    }
}

/// `refusal` of `operation` as it is, noted in the adapter's log where a reason was left out of it.
pub(crate) fn noted(capability: &str, operation: &str, refusal: Refusal) -> Refusal {
    if refusal.detail.contains(UNREPEATED) {
        let count = LEFT_OUT.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        eprintln!("{}", left_out(capability, operation, count));
    }
    refusal
}

/// What `asking` comes to, its failure naming nothing the upstream said: for work an adapter does
/// outside any operation and tells its own log of.
///
/// # Errors
///
/// As `asking` fails, in the adapter's own words or saying that they are left out.
pub async fn unquoted<T>(asking: impl Future<Output = Result<T, Failure>>) -> Result<T, Failure> {
    SAID.scope(Arc::default(), async {
        asking.await.map_err(|failure| match failure {
            Failure::Refused { service, detail } if !was_said(&detail) => Failure::Refused {
                service,
                detail: UNREPEATED.to_owned(),
            },
            Failure::Unsupported {
                service,
                detail,
                behind,
            } if !was_said(&detail) => Failure::Unsupported {
                service,
                detail: UNREPEATED.to_owned(),
                behind,
            },
            Failure::Disallowed { service, detail } if !was_said(&detail) => Failure::Disallowed {
                service,
                detail: UNREPEATED.to_owned(),
            },
            Failure::Closed { service, closed } if !was_said(&closed.opens) => Failure::Closed {
                service,
                closed: closed.without_its_words(),
            },
            failure => failure,
        })
    })
    .await
}

/// What the log says where a reason was left out, the `count`th since the adapter started.
fn left_out(capability: &str, operation: &str, count: u64) -> String {
    format!("a reason was left out at {capability} {operation} ({count} since the adapter started)")
}

/// Whether a secret may cross in what is under way.
pub(crate) fn is_guarded() -> bool {
    SAID.try_with(|_| ()).is_ok()
}

/// `words` as the adapter's own, so that a refusal holding them and nothing else keeps them.
#[must_use]
pub fn own(words: &'static str) -> String {
    said(words.to_owned())
}

/// Whether a refusal may say `name`: the operation under way was asked with it, or no secret
/// crosses in what is under way.
fn may_name(name: &str) -> bool {
    SAID.try_with(|said| said.names.contains(name))
        .unwrap_or(true)
}

/// `words`, none of which an upstream said.
pub(crate) fn said(words: String) -> String {
    let _ = SAID.try_with(|said| {
        said.words
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(words.clone())
    });
    words
}

/// Why `failure` came about, as a sentence that goes on may say it: words of the adapter's own, or
/// that they are left out. Of an operation no secret crosses in, whatever it holds.
pub(crate) fn reason(failure: &Failure) -> String {
    match failure {
        Failure::Refused { detail, .. }
        | Failure::Unsupported { detail, .. }
        | Failure::Disallowed { detail, .. } => {
            if is_guarded() && !was_said(detail) {
                UNREPEATED.to_owned()
            } else {
                detail.clone()
            }
        }
        Failure::Unavailable { .. }
        | Failure::Unauthorised { .. }
        | Failure::Remembered { .. }
        | Failure::Closed { .. } => failure.to_string(),
    }
}

fn is_own(refusal: &Refusal) -> bool {
    match refusal.kind {
        Kind::Unavailable | Kind::Unauthorised => true,
        Kind::Closed => refusal.closed.as_ref().map_or_else(
            || was_said(&refusal.detail),
            |closed| closed.opens.is_empty() || was_said(&closed.opens),
        ),
        Kind::Refused
        | Kind::Unsupported
        | Kind::NotAsked
        | Kind::Disallowed
        | Kind::NotKnown
        | Kind::UnknownOperation => was_said(&refusal.detail),
    }
}

/// Whether the adapter said `words` as its own since the operation began.
fn was_said(words: &str) -> bool {
    SAID.try_with(|said| {
        said.words
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(words)
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests;
