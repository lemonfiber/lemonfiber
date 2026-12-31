//! What an adapter says of an operation a secret crosses in: words of its own alone.
//!
//! The upstream may repeat what it was sent, escaped, encoded or cut short, so nothing is looked
//! for in what it said: whatever is not known to be the adapter's own is left out. An adapter
//! says why in a sentence written into it ([`own`]), and nothing else gets out by itself.

use std::collections::HashSet;
use std::future::Future;
use std::sync::{Mutex, PoisonError};

use lemonfiber_contract::wire::{Answer, Kind, UNREPEATED};
use lemonfiber_contract::Refusal;
use lemonfiber_ports::service::Failure;

tokio::task_local! {
    /// What the adapter said in its own words since the operation began.
    static SAID: Mutex<HashSet<String>>;
}

/// `answering`, for `operation`, which a secret crosses in: a refusal of it holds nothing but the
/// adapter's own words.
pub(crate) async fn guarded(
    operation: &str,
    answering: impl Future<Output = Result<Answer, Refusal>>,
) -> Result<Answer, Refusal> {
    SAID.scope(Mutex::default(), async {
        answering.await.map_err(|refusal| {
            if is_own(&refusal) {
                refusal.in_its_own_words()
            } else {
                refusal.without_its_words(operation).in_its_own_words()
            }
        })
    })
    .await
}

/// What `asking` comes to, its failure naming nothing the upstream said, for the adapter's log.
pub(crate) async fn unquoted<T>(
    asking: impl Future<Output = Result<T, Failure>>,
) -> Result<T, Failure> {
    SAID.scope(Mutex::default(), async {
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
            failure => failure,
        })
    })
    .await
}

/// Whether a secret crosses in what is under way.
pub(crate) fn is_guarded() -> bool {
    SAID.try_with(|_| ()).is_ok()
}

/// `words` as the adapter's own, so that a refusal holding them and nothing else keeps them.
#[must_use]
pub fn own(words: &'static str) -> String {
    said(words.to_owned())
}

/// `words`, none of which an upstream said.
pub(crate) fn said(words: String) -> String {
    let _ = SAID.try_with(|said| {
        said.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(words.clone())
    });
    words
}

fn is_own(refusal: &Refusal) -> bool {
    match refusal.kind {
        Kind::Unavailable | Kind::Unauthorised => true,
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
        said.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(words)
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests;
