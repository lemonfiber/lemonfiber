use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lemonfiber_fixtures::passwords::{a_password, another_password};
use tokio::time::advance;

use super::{CountedBy, Held, Judged, Limits, Rate, Signing};

mod together;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

const MINUTE: Duration = Duration::from_secs(60);

const FIVE_A_DAY: Limits = Limits {
    shuts_out_at: 5,
    counted_by: CountedBy::Account,
    counts_for: Some(DAY),
    forgets_once_taken: false,
    at_once: 3,
    shut_for: Duration::from_secs(130),
    rates: &[],
};

const NAME: &str = "lemonfiber";

/// An upstream that answers each sign-in as told, and how many it was sent.
struct Upstream {
    signing: Signing,
    sent: AtomicU32,
}

impl Upstream {
    fn shutting(limits: Limits) -> Self {
        Self {
            signing: Signing::new(limits),
            sent: AtomicU32::new(0),
        }
    }

    async fn asked(&self, word: &str, judged: Judged) -> Result<Judged, Held> {
        let sending = async {
            self.sent.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(5)).await;
            judged
        };
        self.signing
            .presenting(&[NAME, word], sending, |judged| *judged)
            .await
    }

    fn sent(&self) -> u32 {
        self.sent.load(Ordering::SeqCst)
    }
}

#[tokio::test(start_paused = true)]
async fn an_account_that_was_refused_is_not_presented_again() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();

    let first = upstream.asked(&word, Judged::Refused).await;
    assert_eq!(first, Ok(Judged::Refused));
    for _ in 0..20 {
        let again = upstream.asked(&word, Judged::Refused).await;
        assert_eq!(again, Err(Held::Refused));
    }

    assert_eq!(upstream.sent(), 1);
}

#[tokio::test(start_paused = true)]
async fn another_account_is_presented_and_one_that_is_taken_goes_on() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let _ = upstream.asked(&a_password(), Judged::Refused).await;

    for _ in 0..3 {
        let taken = upstream.asked(&another_password(), Judged::Taken).await;
        assert_eq!(taken, Ok(Judged::Taken));
    }

    assert_eq!(upstream.sent(), 4);
}

#[tokio::test(start_paused = true)]
async fn a_name_and_a_password_split_otherwise_are_another_account() {
    let signing = Signing::new(FIVE_A_DAY);
    let refused = async { Judged::Refused };
    let _ = signing
        .presenting(&["ab", "c"], refused, |judged| *judged)
        .await;

    let other = signing
        .presenting(&["a", "bc"], async { Judged::Taken }, |judged| *judged)
        .await;

    assert_eq!(other, Ok(Judged::Taken));
}

#[tokio::test(start_paused = true)]
async fn a_refusal_the_upstream_forgot_holds_nothing_back() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Refused).await;

    advance(DAY.saturating_sub(Duration::from_secs(1))).await;
    let before = upstream.asked(&word, Judged::Refused).await;
    advance(Duration::from_secs(1)).await;
    let after = upstream.asked(&word, Judged::Refused).await;

    assert_eq!(before, Err(Held::Refused));
    assert_eq!(after, Ok(Judged::Refused));
}

#[tokio::test(start_paused = true)]
async fn an_upstream_that_never_forgets_is_not_asked_again_however_long_it_is() {
    let upstream = Upstream::shutting(Limits {
        counts_for: None,
        ..FIVE_A_DAY
    });
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Refused).await;

    advance(DAY * 400).await;

    let again = upstream.asked(&word, Judged::Refused).await;
    assert_eq!(again, Err(Held::Refused));
}

#[tokio::test(start_paused = true)]
async fn an_upstream_that_was_away_is_asked_again_and_never_as_often_as_it_shuts_out_at() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();

    for _ in 0..20 {
        let _ = upstream.asked(&word, Judged::Refused).await;
        upstream.signing.away();
    }

    assert_eq!(upstream.sent(), FIVE_A_DAY.by_itself());
}

#[tokio::test(start_paused = true)]
async fn no_answer_to_a_sign_in_lets_a_refused_account_be_presented_again() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Refused).await;
    upstream.signing.asked_for(&[NAME, &word]);
    let _ = upstream.asked(&word, Judged::Away).await;

    let again = upstream.asked(&word, Judged::Taken).await;

    assert_eq!(again, Ok(Judged::Taken));
}

#[tokio::test(start_paused = true)]
async fn each_act_of_the_operators_presents_it_once_more_below_that_number() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Refused).await;

    upstream.signing.asked_for(&[NAME, &word]);
    let _ = upstream.asked(&word, Judged::Refused).await;
    let _ = upstream.asked(&word, Judged::Refused).await;
    assert_eq!(upstream.sent(), 2);
    for _ in 0..20 {
        upstream.signing.asked_for(&[NAME, &word]);
        let _ = upstream.asked(&word, Judged::Refused).await;
    }

    assert_eq!(upstream.sent(), FIVE_A_DAY.at_most());
}

#[tokio::test(start_paused = true)]
async fn an_upstream_that_is_shut_is_left_alone_for_a_while_and_refused_nothing() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let shut = upstream.asked(&word, Judged::Shut).await;
    assert_eq!(shut, Ok(Judged::Shut));

    let within = upstream.asked(&word, Judged::Taken).await;
    advance(FIVE_A_DAY.shut_for).await;
    let after = upstream.asked(&word, Judged::Taken).await;

    assert_eq!(within, Err(Held::Shut));
    assert_eq!(after, Ok(Judged::Taken));
}

#[tokio::test(start_paused = true)]
async fn an_act_of_the_operators_asks_an_upstream_that_was_shut_once() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Shut).await;
    upstream.signing.asked_for(&[NAME, &word]);

    let asked = upstream.asked(&word, Judged::Shut).await;
    let next = upstream.asked(&word, Judged::Shut).await;

    assert_eq!(asked, Ok(Judged::Shut));
    assert_eq!(next, Err(Held::Shut));
}

#[tokio::test(start_paused = true)]
async fn an_account_the_upstream_was_given_is_presented_again() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Refused).await;
    upstream.signing.given(&[NAME, &word]);

    let given = upstream.asked(&word, Judged::Taken).await;

    assert_eq!(given, Ok(Judged::Taken));
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_says_nothing_of_the_account_holds_nothing_back() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();

    for _ in 0..3 {
        let answer = upstream.asked(&word, Judged::Nothing).await;
        assert_eq!(answer, Ok(Judged::Nothing));
    }
}

#[tokio::test(start_paused = true)]
async fn sign_ins_at_once_with_a_wrong_account_present_it_once() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();

    let all = (0..20).map(|_| upstream.asked(&word, Judged::Refused));
    let _ = futures_util::future::join_all(all).await;

    assert_eq!(upstream.sent(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_password_changed_under_sign_ins_at_once_is_refused_less_often_than_that_number() {
    let upstream = Upstream::shutting(Limits {
        at_once: 20,
        ..FIVE_A_DAY
    });
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Taken).await;

    let all = (0..20).map(|_| upstream.asked(&word, Judged::Refused));
    let _ = futures_util::future::join_all(all).await;

    let refused = upstream.sent() - 1;
    assert_eq!(refused, FIVE_A_DAY.by_itself());
}

#[tokio::test(start_paused = true)]
async fn half_of_the_sign_ins_an_upstream_lets_through_are_left_to_everybody_else() {
    let upstream = Upstream::shutting(Limits {
        rates: &[
            Rate {
                sign_ins: 4,
                within: MINUTE,
            },
            Rate {
                sign_ins: 6,
                within: DAY,
            },
        ],
        ..FIVE_A_DAY
    });
    let word = a_password();
    let mut answered = Vec::new();

    for _ in 0..2 {
        for _ in 0..3 {
            answered.push(upstream.asked(&word, Judged::Taken).await.is_ok());
        }
        advance(MINUTE).await;
    }
    let that_day = upstream.asked(&word, Judged::Taken).await;
    advance(DAY).await;
    let the_next = upstream.asked(&word, Judged::Taken).await;

    assert_eq!(answered, [true, true, false, true, false, false]);
    assert_eq!(that_day, Err(Held::TooOften));
    assert_eq!(the_next, Ok(Judged::Taken));
}

#[test]
fn at_least_one_sign_in_is_let_through_whatever_the_number() {
    for shuts_out_at in 0..=3 {
        let limits = Limits {
            shuts_out_at,
            at_once: 0,
            ..FIVE_A_DAY
        };
        assert_eq!(limits.by_itself(), 1);
        assert_eq!(limits.places(), 1);
    }
    let one = Rate {
        sign_ins: 1,
        within: MINUTE,
    };
    assert_eq!(one.ours(), 1);
}

const FIVE_FOR_WHOEVER_ASKS: Limits = Limits {
    counted_by: CountedBy::WhoeverAsks,
    counts_for: None,
    ..FIVE_A_DAY
};

/// An account refused as often as it is by itself, and other passwords entered wrongly after it,
/// for the same name, at an upstream that counts by account and at one that counts whoever asks.
#[tokio::test(start_paused = true)]
async fn passwords_an_upstream_counts_together_never_reach_its_number_together() {
    let by_account = Limits {
        counted_by: CountedBy::Account,
        ..FIVE_FOR_WHOEVER_ASKS
    };
    for limits in [FIVE_FOR_WHOEVER_ASKS, by_account] {
        let upstream = Upstream::shutting(limits);
        let old = a_password();
        for _ in 0..5 {
            let _ = upstream.asked(&old, Judged::Refused).await;
            upstream.signing.away();
        }
        assert_eq!(upstream.sent(), limits.by_itself());

        let first = upstream.asked("first", Judged::Refused).await;
        let second = upstream.asked("second", Judged::Refused).await;
        for word in [old.as_str(), "first", "second", "third"] {
            upstream.signing.away();
            upstream.signing.asked_for(&[NAME, word]);
            let _ = upstream.asked(word, Judged::Refused).await;
        }

        assert_eq!(first, Ok(Judged::Refused));
        assert_eq!(second, Err(Held::Full { clears_in: None }));
        assert_eq!(upstream.sent(), limits.at_most());
    }
}

/// Another name's refusals leave room at an upstream that counts by account, and none at one
/// that counts whoever asks.
#[tokio::test(start_paused = true)]
async fn another_name_has_room_only_where_the_upstream_counts_by_account() {
    for (counted_by, shown) in [(CountedBy::Account, true), (CountedBy::WhoeverAsks, false)] {
        let upstream = Upstream::shutting(Limits {
            counted_by,
            ..FIVE_A_DAY
        });
        for word in ["one", "two", "three", "four"] {
            let _ = upstream.asked(word, Judged::Refused).await;
        }

        let sending = async { Judged::Taken };
        let other = upstream
            .signing
            .presenting(&["another", "word"], sending, |judged| *judged)
            .await;

        assert_eq!(other.is_ok(), shown, "{counted_by:?}");
    }
}

/// However many others are refused, the account the upstream takes goes on, and is itself refused
/// once without reaching the number.
#[tokio::test(start_paused = true)]
async fn others_that_are_refused_leave_a_place_to_the_account_that_is_taken() {
    let upstream = Upstream::shutting(FIVE_FOR_WHOEVER_ASKS);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Taken).await;
    for wrong in ["one", "two", "three", "four", "five"] {
        let _ = upstream.asked(wrong, Judged::Refused).await;
        upstream.signing.asked_for(&[NAME, "one"]);
        let _ = upstream.asked("one", Judged::Refused).await;
    }
    assert_eq!(upstream.sent(), 1 + FIVE_FOR_WHOEVER_ASKS.by_itself());

    let still = upstream.asked(&word, Judged::Taken).await;
    let changed = upstream.asked(&word, Judged::Refused).await;
    let after = upstream.asked(&word, Judged::Refused).await;

    assert_eq!((still, changed), (Ok(Judged::Taken), Ok(Judged::Refused)));
    assert_eq!(after, Err(Held::Refused));
}

#[tokio::test(start_paused = true)]
async fn an_account_not_shown_yet_is_told_how_long_until_there_is_room_for_it() {
    let upstream = Upstream::shutting(Limits {
        counts_for: Some(DAY),
        ..FIVE_FOR_WHOEVER_ASKS
    });
    for word in ["one", "two", "three", "four"] {
        let _ = upstream.asked(word, Judged::Refused).await;
        advance(MINUTE).await;
    }

    let held = upstream.asked("five", Judged::Taken).await;
    let Err(Held::Full {
        clears_in: Some(wait),
    }) = held
    else {
        unreachable!("there is no room for it: {held:?}");
    };
    assert!(wait < DAY && wait + MINUTE * 5 > DAY, "{wait:?}");
    advance(wait).await;

    let then = upstream.asked("five", Judged::Taken).await;
    assert_eq!(then, Ok(Judged::Taken));
}

/// A sign-in the upstream takes makes room for others only where the upstream forgets by it.
#[tokio::test(start_paused = true)]
async fn an_account_that_is_taken_makes_room_only_where_the_upstream_forgets_by_it() {
    for (forgets_once_taken, shown) in [(true, 3), (false, 1)] {
        let upstream = Upstream::shutting(Limits {
            forgets_once_taken,
            ..FIVE_FOR_WHOEVER_ASKS
        });
        let _ = upstream.asked("one", Judged::Refused).await;
        let _ = upstream.asked("two", Judged::Refused).await;
        let _ = upstream.asked(&a_password(), Judged::Taken).await;
        let before = upstream.sent();

        for word in ["three", "four", "five", "six"] {
            let _ = upstream.asked(word, Judged::Refused).await;
        }

        assert_eq!(upstream.sent() - before, shown, "{forgets_once_taken}");
    }
}

/// The account the upstream took is refused under several sign-ins at once, others having been
/// refused since.
#[tokio::test(start_paused = true)]
async fn a_password_changed_after_others_were_refused_does_not_reach_the_number_either() {
    let upstream = Upstream::shutting(FIVE_FOR_WHOEVER_ASKS);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Taken).await;
    let _ = upstream.asked("one", Judged::Refused).await;
    let _ = upstream.asked("two", Judged::Refused).await;

    let all = (0..20).map(|_| upstream.asked(&word, Judged::Refused));
    let _ = futures_util::future::join_all(all).await;

    let refused = upstream.sent() - 1;
    assert!(refused < FIVE_FOR_WHOEVER_ASKS.shuts_out_at, "{refused}");
}

/// An act of the operator's presents one refused account once more, and nothing outside it does.
#[tokio::test(start_paused = true)]
async fn what_answers_an_act_of_the_operators_presents_a_refused_account_once_more() {
    let upstream = Upstream::shutting(FIVE_A_DAY);
    let word = a_password();
    let _ = upstream.asked(&word, Judged::Refused).await;

    let both = super::for_the_operator(async {
        let first = upstream.asked(&word, Judged::Refused).await;
        (first, upstream.asked(&word, Judged::Refused).await)
    })
    .await;
    let after = upstream.asked(&word, Judged::Refused).await;

    assert_eq!(both, (Ok(Judged::Refused), Err(Held::Refused)));
    assert_eq!(after, Err(Held::Refused));
    for _ in 0..20 {
        let _ = super::for_the_operator(upstream.asked(&word, Judged::Refused)).await;
    }
    assert_eq!(upstream.sent(), FIVE_A_DAY.at_most());
}
