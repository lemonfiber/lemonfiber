use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::Session;

const OURS: [&str; 2] = ["lemonfiber", "ours"];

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

    let all = (0..20).map(|_| session.open(&OURS, None, opening.next()));
    let answered = futures_util::future::join_all(all).await;

    assert!(answered.iter().all(|one| *one == Ok(1)), "{answered:?}");
}

#[tokio::test(start_paused = true)]
async fn all_whose_session_was_refused_at_once_are_answered_the_one_that_replaced_it() {
    let (session, opening) = (Session::default(), Opening::default());
    let first = session.open(&OURS, None, opening.next()).await;
    assert_eq!(first, Ok(1));

    let all = (0..20).map(|_| session.open(&OURS, Some(&1), opening.next()));
    let answered = futures_util::future::join_all(all).await;

    assert!(answered.iter().all(|one| *one == Ok(2)), "{answered:?}");
}

#[tokio::test(start_paused = true)]
async fn a_session_that_was_ended_or_could_not_be_opened_is_not_held() {
    let (session, opening) = (Session::default(), Opening::default());
    let _ = session.open(&OURS, None, opening.next()).await;

    session.end().await;
    let after_the_end = session.open(&OURS, None, opening.next()).await;
    let refused = async { Err("refused".to_owned()) };
    let none = session.open(&OURS, Some(&2), refused).await;
    let after_that = session.open(&OURS, None, opening.next()).await;

    assert_eq!(after_the_end, Ok(2));
    assert_eq!(none, Err("refused".to_owned()));
    assert_eq!(after_that, Ok(3));
}

/// The adapter was handed another password, or another name, while the session of the one before
/// it still stands: whoever asks is answered what the upstream says to the one handed over.
#[tokio::test(start_paused = true)]
async fn a_session_is_never_the_answer_to_another_account_than_the_one_it_was_opened_with() {
    let others: [&[&str]; 4] = [
        &["lemonfiber", "another"],
        &["another", "ours"],
        &["lemonfiberours"],
        &["lemonfiber"],
    ];
    for other in others {
        let (session, opening) = (Session::default(), Opening::default());
        let _ = session.open(&OURS, None, opening.next()).await;

        let refused = async { Err("refused".to_owned()) };
        let told = session.open(other, None, refused).await;
        let ours = session.open(&OURS, None, opening.next()).await;

        assert_eq!(told, Err("refused".to_owned()), "{other:?}");
        assert_eq!(ours, Ok(2), "{other:?}");
    }
}

/// Two accounts asked for at once are each answered their own session.
#[tokio::test(start_paused = true)]
async fn accounts_asked_for_at_once_are_answered_their_own_session() {
    let session = Session::default();
    let other = ["lemonfiber", "another"];
    let opening = |word: &'static str| async move {
        tokio::time::sleep(Duration::from_millis(5)).await;
        Ok::<_, String>(word)
    };

    let (ours, theirs) = tokio::join!(
        session.open(&OURS, None, opening("ours")),
        session.open(&other, None, opening("theirs")),
    );

    assert_eq!((ours, theirs), (Ok("ours"), Ok("theirs")));
}
