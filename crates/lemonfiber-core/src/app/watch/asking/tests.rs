use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::{Asking, PATIENCE};

/// A question that is not answered in time is asked once, waited for once, and answered
/// when its answer comes.
#[tokio::test(start_paused = true)]
async fn a_question_nothing_answers_is_not_asked_again() {
    let asked = AtomicUsize::new(0);
    let ask = || async {
        asked.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(PATIENCE * 2).await;
        7
    };
    let mut asking = Asking::new();
    let began = tokio::time::Instant::now();

    assert_eq!(asking.answer(ask).await, None);
    let waited = began.elapsed();
    assert!(waited >= PATIENCE);
    assert_eq!(asking.answer(ask).await, None);
    assert!(began.elapsed() < waited + Duration::from_millis(5));

    tokio::time::sleep(PATIENCE * 2).await;
    assert_eq!(asking.answer(ask).await, Some(7));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}
