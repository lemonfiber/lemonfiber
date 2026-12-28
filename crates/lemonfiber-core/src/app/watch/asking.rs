//! A question a drive may never answer, asked without waiting on it for ever.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// How long a watch waits for a first answer before it goes on without one.
pub(super) const PATIENCE: Duration = Duration::from_secs(5);

/// Behind a lock nothing waits on, so what holds a question can be shared between threads.
type Going<'a, T> = Mutex<Pin<Box<dyn Future<Output = T> + Send + 'a>>>;

/// One question at a time, kept until it is answered: nothing asks it again meanwhile.
pub(super) struct Asking<'a, T>(Option<Going<'a, T>>);

impl<'a, T> Asking<'a, T> {
    /// A question nobody has asked yet.
    pub(super) const fn new() -> Self {
        Self(None)
    }

    /// What the question still open answers, or `ask` where none is; nothing where no
    /// answer comes in time. One already waited for is not waited for again.
    pub(super) async fn answer<F>(&mut self, ask: impl FnOnce() -> F) -> Option<T>
    where
        F: Future<Output = T> + Send + 'a,
    {
        let patience = if self.0.is_some() {
            Duration::ZERO
        } else {
            PATIENCE
        };
        let going = self
            .0
            .get_or_insert_with(|| Mutex::new(Box::pin(ask())))
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        let answer = tokio::time::timeout(patience, going.as_mut()).await.ok()?;
        self.0 = None;
        Some(answer)
    }
}

#[cfg(test)]
mod tests;
