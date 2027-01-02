//! Sign-ins that wait for one another, and those whose caller goes away before the upstream
//! answered.

use std::sync::atomic::Ordering;
use std::time::Duration;

use lemonfiber_fixtures::passwords::a_password;
use tokio::time::{advance, timeout};

use super::{DAY, FIVE_A_DAY, FIVE_FOR_WHOEVER_ASKS, NAME, Upstream};
use crate::signing::{Held, Judged, Limits, Session};

/// Less than an [`Upstream`] takes to answer.
const TOO_SOON: Duration = Duration::from_millis(1);

impl Upstream {
    /// A sign-in with `word` whose caller goes away while it is under way, or why there was none.
    async fn left(&self, word: &str) -> Option<Held> {
        let asked = timeout(TOO_SOON, self.asked(word, Judged::Refused)).await;
        asked.ok().and_then(Result::err)
    }
}

/// The account taken waits behind others that are refused, and is then refused itself.
#[tokio::test(start_paused = true)]
async fn what_was_refused_while_sign_ins_waited_counts_when_they_begin() {
    let upstream = Upstream::shutting(FIVE_FOR_WHOEVER_ASKS);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Taken).await;

    let again = word.as_str();
    let words = ["one", "two", "three", again, again, again, again];
    let all = words.map(|word| upstream.asked(word, Judged::Refused));
    let _ = futures_util::future::join_all(all).await;

    let refused = upstream.sent() - 1;
    assert_eq!(refused, FIVE_FOR_WHOEVER_ASKS.at_most());
}

#[tokio::test(start_paused = true)]
async fn sign_ins_nobody_waited_for_hold_the_next_one_back_below_the_number_it_shuts_out_at() {
    for (counts_for, clears) in [(Some(DAY), true), (None, false)] {
        let upstream = Upstream::shutting(Limits {
            counts_for,
            ..FIVE_A_DAY
        });
        let word = a_password();

        for _ in 0..FIVE_A_DAY.at_most() {
            assert_eq!(upstream.left(&word).await, None);
        }
        let next = upstream.left(&word).await;
        advance(DAY).await;
        let a_day_later = upstream.left(&word).await;

        assert!(
            matches!(next, Some(Held::Full { clears_in }) if clears_in.is_some() == clears),
            "{next:?}"
        );
        assert_eq!(a_day_later.is_none(), clears, "{a_day_later:?}");
    }
}

/// However often it happens, a sign-in the upstream takes settles those nobody waited for.
#[tokio::test(start_paused = true)]
async fn a_good_sign_in_leaves_nothing_of_those_nobody_waited_for() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();

    for _ in 0..10 {
        for _ in 0..FIVE_A_DAY.by_itself() {
            assert_eq!(upstream.left(&word).await, None);
        }
        let taken = upstream.asked(&word, Judged::Taken).await;
        assert_eq!(taken, Ok(Judged::Taken));
    }
}

/// Where the upstream forgets by a sign-in it takes, it forgets those of other accounts that
/// nobody waited for as well, and only there.
#[tokio::test(start_paused = true)]
async fn a_good_sign_in_makes_room_for_others_nobody_waited_for_only_where_it_forgets() {
    for forgets_once_taken in [true, false] {
        let upstream = Upstream::shutting(Limits {
            forgets_once_taken,
            ..FIVE_A_DAY
        });
        for word in ["one", "two", "three"] {
            assert_eq!(upstream.left(word).await, None);
        }
        let _ = upstream.asked(&a_password(), Judged::Taken).await;

        let next = upstream.left("four").await;

        assert_eq!(next.is_none(), forgets_once_taken, "{next:?}");
    }
}

/// The refusal of an account says that those nobody waited for were refused as well, so another
/// password of the same name has room for one fewer.
#[tokio::test(start_paused = true)]
async fn a_refusal_counts_those_nobody_waited_for_as_refused_too() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.left(&word).await;
    let _ = upstream.left(&word).await;

    let refused = upstream.asked(&word, Judged::Refused).await;
    let again = upstream.asked(&word, Judged::Refused).await;
    let other = upstream.asked("other", Judged::Taken).await;
    let wrong = upstream.asked("wrong", Judged::Refused).await;

    assert_eq!(refused, Ok(Judged::Refused));
    assert_eq!(again, Err(Held::Refused));
    assert_eq!(other, Ok(Judged::Taken));
    assert!(matches!(wrong, Err(Held::Full { .. })), "{wrong:?}");
}

/// An answer that says nothing of the account settles nothing.
#[tokio::test(start_paused = true)]
async fn no_other_answer_settles_what_nobody_waited_for() {
    for judged in [Judged::Shut, Judged::Away, Judged::Nothing] {
        let upstream = Upstream::shutting(Limits {
            shut_for: Duration::ZERO,
            ..FIVE_A_DAY
        });
        let word = a_password();
        for _ in 0..FIVE_A_DAY.by_itself() {
            let _ = upstream.left(&word).await;
        }

        let answered = upstream.asked(&word, judged).await;
        let _ = upstream.left(&word).await;
        let next = upstream.left(&word).await;

        assert_eq!(answered, Ok(judged));
        assert!(matches!(next, Some(Held::Full { .. })), "{next:?}");
    }
}

/// An account the upstream is given may have been a wrong one until then.
#[tokio::test(start_paused = true)]
async fn an_account_given_to_the_upstream_was_refused_where_nobody_waited() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    for _ in 0..FIVE_A_DAY.by_itself() {
        let _ = upstream.left(&word).await;
    }

    upstream.signing.given(&[NAME, &word]);
    let taken = upstream.asked(&word, Judged::Taken).await;
    let wrong = upstream.asked("wrong", Judged::Refused).await;

    assert_eq!(taken, Ok(Judged::Taken));
    assert!(matches!(wrong, Err(Held::Full { .. })), "{wrong:?}");
}

/// The upstream took the account, and nobody waited for a later answer: the next sign-in with it
/// is under way alone, since its password may have changed.
#[tokio::test(start_paused = true)]
async fn the_sign_in_after_one_nobody_waited_for_goes_alone() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Taken).await;
    let _ = upstream.left(&word).await;

    let all = (0..20).map(|_| upstream.asked(&word, Judged::Refused));
    let _ = futures_util::future::join_all(all).await;

    assert_eq!(upstream.sent(), 3);
}

/// An act of the operator's presents a refused account once, whether or not they wait.
#[tokio::test(start_paused = true)]
async fn an_act_nobody_waited_for_is_taken_up_all_the_same() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Refused).await;
    upstream.signing.away();
    upstream.signing.asked_for(&[NAME, &word]);

    let first = upstream.left(&word).await;
    let next = upstream.left(&word).await;

    assert_eq!((first, next), (None, Some(Held::Refused)));
}

/// Whoever opens the one session goes away while others wait for it, again and again: the next
/// of them opens it, and the account is never held back.
#[tokio::test(start_paused = true)]
async fn a_session_whose_opener_went_away_is_opened_by_the_next_who_waits() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let account = [NAME, word.as_str()];
    let session = Session::default();
    let opening = || async {
        let sent = upstream.sent();
        upstream.asked(&word, Judged::Taken).await.map(|_| sent)
    };

    for round in 0..10 {
        session.end().await;
        let gone = timeout(TOO_SOON, session.open(&account, None, opening()));
        let waiting = (0..5).map(|_| session.open(&account, None, opening()));

        let (gone, answered) = tokio::join!(gone, futures_util::future::join_all(waiting));

        assert!(gone.is_err());
        let opened = round * 2 + 1;
        assert!(
            answered.iter().all(|one| *one == Ok(opened)),
            "{answered:?}"
        );
    }
    assert_eq!(upstream.sent.load(Ordering::SeqCst), 20);
}
