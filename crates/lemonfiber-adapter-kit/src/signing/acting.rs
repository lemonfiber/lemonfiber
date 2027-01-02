//! Whether an operation is answered for an act of the operator's.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

tokio::task_local! {
    /// Whether the act may still present an account once more.
    static ASKED: Arc<AtomicBool>;
}

/// `answering`, for an act of the operator's: the first account it presents that the upstream
/// refused before is presented once more.
pub(crate) async fn for_the_operator<F: Future>(answering: F) -> F::Output {
    ASKED
        .scope(Arc::new(AtomicBool::new(true)), answering)
        .await
}

/// `work`, answered for the act of the operator's under way, where there is one.
pub(crate) fn continued<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let asked = ASKED.try_with(Arc::clone).ok();
    async move {
        match asked {
            Some(asked) => ASKED.scope(asked, work).await,
            None => work.await,
        }
    }
}

/// Whether this is answered for an act of the operator's that presented no account once more
/// yet, taken up by asking.
pub(crate) fn taken_up() -> bool {
    ASKED
        .try_with(|asked| asked.swap(false, Ordering::Relaxed))
        .unwrap_or(false)
}
