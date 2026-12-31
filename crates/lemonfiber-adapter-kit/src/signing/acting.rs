//! Whether an operation is answered for an act of the operator's.

use std::cell::Cell;
use std::future::Future;

tokio::task_local! {
    /// Whether the act may still present an account once more.
    static ASKED: Cell<bool>;
}

/// `answering`, for an act of the operator's: the first account it presents that the upstream
/// refused before is presented once more.
pub(crate) async fn for_the_operator<F: Future>(answering: F) -> F::Output {
    ASKED.scope(Cell::new(true), answering).await
}

/// Whether this is answered for an act of the operator's that presented no account once more
/// yet, taken up by asking.
pub(super) fn taken_up() -> bool {
    ASKED.try_with(Cell::take).unwrap_or(false)
}
