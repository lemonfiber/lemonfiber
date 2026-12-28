//! File work a drive may never finish, asked without waiting on it for ever.

use std::time::Duration;

use tokio::task::JoinHandle;

/// One piece of such work at a time.
#[derive(Default)]
pub(super) struct Writing(Option<JoinHandle<()>>);

impl Writing {
    /// Do `work`, going on after `patience` where it is not done yet; not at all while what
    /// was asked before is still going. Whether it was begun.
    pub(super) async fn begun(
        &mut self,
        patience: Duration,
        work: impl FnOnce() + Send + 'static,
    ) -> bool {
        if self.0.as_ref().is_some_and(|going| !going.is_finished()) {
            return false;
        }
        let mut going = tokio::task::spawn_blocking(work);
        let done = tokio::time::timeout(patience, &mut going).await.is_ok();
        self.0 = (!done).then_some(going);
        true
    }
}

#[cfg(test)]
mod tests;
