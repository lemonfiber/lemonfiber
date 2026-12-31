use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::Session;

/// Opens the sessions `1`, `2` and so on, each taking a while.
#[derive(Default)]
struct Opening(AtomicU32);

impl Opening {
    async fn next(&self) -> Result<u32, String> {
        tokio::time::sleep(Duration::from_millis(5)).await;
        Ok(self.0.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

#[tokio::test(start_paused = true)]
async fn all_who_ask_at_once_are_answered_the_one_session_that_was_opened() {
    let (session, opening) = (Session::default(), Opening::default());

    let all = (0..20).map(|_| session.open(None, opening.next()));
    let answered = futures_util::future::join_all(all).await;

    assert!(answered.iter().all(|one| *one == Ok(1)), "{answered:?}");
}

#[tokio::test(start_paused = true)]
async fn all_whose_session_was_refused_at_once_are_answered_the_one_that_replaced_it() {
    let (session, opening) = (Session::default(), Opening::default());
    let first = session.open(None, opening.next()).await;
    assert_eq!(first, Ok(1));

    let all = (0..20).map(|_| session.open(Some(&1), opening.next()));
    let answered = futures_util::future::join_all(all).await;

    assert!(answered.iter().all(|one| *one == Ok(2)), "{answered:?}");
}

#[tokio::test(start_paused = true)]
async fn a_session_that_was_ended_or_could_not_be_opened_is_not_held() {
    let (session, opening) = (Session::default(), Opening::default());
    let _ = session.open(None, opening.next()).await;

    session.end().await;
    let after_the_end = session.open(None, opening.next()).await;
    let refused = async { Err("refused".to_owned()) };
    let none = session.open(Some(&2), refused).await;
    let after_that = session.open(None, opening.next()).await;

    assert_eq!(after_the_end, Ok(2));
    assert_eq!(none, Err("refused".to_owned()));
    assert_eq!(after_that, Ok(3));
}
