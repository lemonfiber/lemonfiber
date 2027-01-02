//! A task an operation starts, which goes on with what the operation keeps.

use std::future::Future;

use tokio::task::JoinHandle;

use crate::{guarding, presented, signing};

/// `work` on a task of its own, as [`tokio::spawn`] starts one. What it presents is left out of the
/// refusals of the operation under way, what it says as the adapter's own is kept in them, and it
/// is answered for the operator where the operation is. A task started any other way is none of
/// these.
pub fn spawned<F>(work: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    tokio::spawn(signing::continued(guarding::continued(
        presented::continued(work),
    )))
}

#[cfg(test)]
mod tests;
