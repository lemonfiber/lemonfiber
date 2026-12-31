//! Every refusal of who is asking that the core says, each in its own words.

use std::time::Duration;

use crate::error::codes::admit::{
    CHOOSE_FIRST, CLAIMED_ALREADY, CLAIM_UNANSWERED, CLAIM_UNCERTAIN, CODE_NOT_WAITING,
    EARLIER_COUNTS, NOT_OPEN, NOT_THE_PASSWORD, NOT_YOURS, NO_SESSION, RESET_UNFINISHED,
    SHORT_CHOICE, SIGNS_IN_BY_PASSWORD, TOO_MANY_ATTEMPTS, TOO_MANY_CODES, UNCONFIRMED,
};
use crate::error::{Code, Problem, Remedy};

/// Every code who is asking is refused with.
pub const REFUSALS: [Code; 16] = [
    NOT_YOURS,
    UNCONFIRMED,
    NOT_THE_PASSWORD,
    TOO_MANY_ATTEMPTS,
    NOT_OPEN,
    SHORT_CHOICE,
    CODE_NOT_WAITING,
    TOO_MANY_CODES,
    SIGNS_IN_BY_PASSWORD,
    NO_SESSION,
    CLAIMED_ALREADY,
    CHOOSE_FIRST,
    CLAIM_UNANSWERED,
    RESET_UNFINISHED,
    CLAIM_UNCERTAIN,
    EARLIER_COUNTS,
];

const AT_THE_DOOR: &str = "Nothing was opened, and no session was begun.";

impl super::Caller {
    /// The refusal of a caller whose account could not be checked with the media server.
    #[must_use]
    pub fn unconfirmed() -> Box<Problem> {
        Box::new(Problem::new(
            UNCONFIRMED,
            "This account could not be checked with the media server, so nobody was identified. \
             Nothing about the account has changed.",
            "Nobody was identified, so nothing was answered. The account has not been removed and \
             the session has not ended.",
            Remedy::new("Try again once the media server is running"),
        ))
    }

    /// The refusal of a caller asking for what belongs to somebody else, or to whoever
    /// looks after this machine.
    #[must_use]
    pub fn not_yours() -> Box<Problem> {
        Box::new(Problem::new(
            NOT_YOURS,
            "This is not something this account may ask for.",
            "Nothing is wrong with the account. What was asked for belongs to somebody else, or \
             to whoever looks after this machine.",
            Remedy::new("Ask whoever looks after this machine if you need it"),
        ))
    }

    /// The refusal of a caller whose wrong answers have earned a wait of `left`.
    #[must_use]
    pub fn held(left: Duration) -> Box<Problem> {
        let seconds = left.as_secs().max(1);
        Box::new(
            Problem::new(
                TOO_MANY_ATTEMPTS,
                format!("Too many wrong passwords and keys. Try again in {seconds} seconds."),
                "This surface has stopped looking at passwords and keys for a while. Another \
                 attempt now makes the wait longer.",
                Remedy::new("Wait as long as the refusal says, then try once more")
                    .with_detail("Retry-After"),
            )
            .waiting(left),
        )
    }
}

/// The password offered proves nobody.
#[must_use]
pub fn not_the_password() -> Box<Problem> {
    Box::new(Problem::new(
        NOT_THE_PASSWORD,
        "That is not the password for this machine.",
        AT_THE_DOOR,
        Remedy::new("Check the password and try again"),
    ))
}

/// The invitation cannot be claimed.
#[must_use]
pub fn not_open() -> Box<Problem> {
    Box::new(Problem::new(
        NOT_OPEN,
        "This invitation can no longer be claimed.",
        "Nothing was set, and no session was begun. The same is said whether the invitation ran \
         out, was declined, was replaced by a newer one or was never one.",
        Remedy::new("Ask whoever invited you for a new invitation"),
    ))
}

/// The password chosen at a claim is too short.
#[must_use]
pub fn short_choice() -> Box<Problem> {
    Box::new(Problem::new(
        SHORT_CHOICE,
        "That password is too short to choose.",
        "Nothing was set. The invitation still stands and can be claimed with a longer \
         password.",
        Remedy::new(format!(
            "Choose a password of at least {} characters",
            crate::admission::LEAST
        )),
    ))
}

/// The sign-in by a code cannot be finished.
#[must_use]
pub fn not_waiting() -> Box<Problem> {
    Box::new(Problem::new(
        CODE_NOT_WAITING,
        "This sign-in by a code can no longer be finished.",
        "No session was begun. The same is said whether the code lapsed, was used already, \
         was asked for by another session or was never one.",
        Remedy::new("Ask for a new code and approve it before it lapses"),
    ))
}

/// This source has asked for as many codes as it may for `left`.
#[must_use]
pub fn too_many_codes(left: Duration) -> Box<Problem> {
    let seconds = left.as_secs().max(1);
    Box::new(
        Problem::new(
            TOO_MANY_CODES,
            format!("Too many sign-in codes asked for. Try again in {seconds} seconds."),
            "This device or session has asked for as many sign-in codes as it may for now. \
             Other devices are still given codes.",
            Remedy::new("Wait as long as the refusal says, or finish a code already shown")
                .with_detail("Retry-After"),
        )
        .waiting(left),
    )
}

/// The household signs in only by name and password.
#[must_use]
pub fn signs_in_by_password() -> Box<Problem> {
    Box::new(Problem::new(
        SIGNS_IN_BY_PASSWORD,
        "This household signs in with a name and password.",
        "No code was asked for. This household keeps its own accounts, so its members sign in \
         with a name and password.",
        Remedy::new("Sign in with the member's name and password"),
    ))
}

/// This machine would not supply the bytes a session's secret is made of.
#[must_use]
pub fn no_session() -> Box<Problem> {
    Box::new(Problem::new(
        NO_SESSION,
        "No session could be begun.",
        "The password was right and no session was begun, because a session's secret is \
         unpredictable bytes this machine supplies and it would not supply them.",
        Remedy::new(
            "Try again, and if it happens twice the operating system's own random source is at \
             fault",
        ),
    ))
}

/// A password was chosen with this invitation before.
#[must_use]
pub fn claimed_already() -> Box<Problem> {
    Box::new(Problem::new(
        CLAIMED_ALREADY,
        "This invitation was used already.",
        "Somebody chose a password with it, and that password opens the account.",
        Remedy::new(
            "Sign in with that password if it was you, and tell whoever invited you if it was not",
        ),
    ))
}

/// The password offered was a one-time code.
#[must_use]
pub fn choose_first() -> Box<Problem> {
    Box::new(Problem::new(
        CHOOSE_FIRST,
        "This code doesn't work here. Choose a password of your own first.",
        "That was a one-time code, which opens the media server once and never lemonfiber. No \
         session was begun.",
        Remedy::new(
            "Open the personal link from the invitation to choose a password, then sign in with it",
        ),
    ))
}

/// The password offered is one the account had before a reset that was not finished.
#[must_use]
pub fn reset_unfinished() -> Box<Problem> {
    Box::new(Problem::new(
        RESET_UNFINISHED,
        "This password doesn't work here. Your account is waiting for a new link.",
        "Whoever looks after this house began to give the account a new way in, and that was not \
         finished. No session was begun.",
        Remedy::new("Ask them for a new personal link, and choose a password with it"),
    ))
}

/// The claim could not be asked for, so nothing changed.
#[must_use]
pub fn unanswered() -> Box<Problem> {
    Box::new(Problem::new(
        CLAIM_UNANSWERED,
        "The password could not be set now.",
        "What sets it did not answer. Nothing was changed, and the invitation still stands.",
        Remedy::new("Try again in a few minutes"),
    ))
}

/// Whether the password chosen at a claim was set is not known: nobody could be certain, or no
/// answer came.
#[must_use]
pub fn uncertain(is_open: bool) -> Box<Problem> {
    let (meaning, remedy) = if is_open {
        (
            "What sets it could not make certain which password opens the account. The \
             invitation stays open.",
            "Try to sign in with the password you chose, and if that does not work, use the \
             invitation again",
        )
    } else {
        (
            "What sets it could not make certain which password opens the account, and the \
             invitation is not open any more.",
            "Try to sign in with the password you chose, and if that does not work, ask whoever \
             invited you for a new link",
        )
    };
    Box::new(Problem::new(
        CLAIM_UNCERTAIN,
        "It is not certain that the password was set.",
        meaning,
        Remedy::new(remedy),
    ))
}

/// The password offered at a claim was not set, since one chosen before counts.
#[must_use]
pub fn earlier_counts() -> Box<Problem> {
    Box::new(Problem::new(
        EARLIER_COUNTS,
        "This password was not set. The one chosen before counts.",
        "Somebody chose a password with this invitation before, and the one offered now does not \
         open the account.",
        Remedy::new(
            "Sign in with the password chosen before, and ask whoever invited you for a new link \
             if nobody knows it",
        ),
    ))
}
