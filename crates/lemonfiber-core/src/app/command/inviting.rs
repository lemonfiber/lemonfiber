//! Offering somebody in the house an account they can claim.
//!
//! Its own file beside the command that carries it, the way every other value a
//! command carries has one.

use super::Allowance;

/// Who is being offered an account, what it lets them watch, and whether to make it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inviting {
    /// What they will sign in as.
    pub name: String,
    /// What the account is to let them watch.
    pub allowance: Allowance,
    /// Make the account; unconfirmed, what it would grant is said and none is made.
    pub confirm: bool,
    /// Give a one-time code beside the personal link.
    pub with_code: bool,
}

/// Who is being given a new way in to the account they have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reissuing {
    /// Whose account.
    pub name: String,
    /// Give a one-time code beside the personal link.
    pub with_code: bool,
    /// A device of theirs is lost, so everybody is signed out of the request service too.
    pub lost: bool,
    /// Go ahead for a lost device; unconfirmed, what it comes to is said and nothing is done.
    /// Where none is lost there is nothing to confirm. Read at the command line alone.
    pub confirm: bool,
    /// The offer a reading gave, which asked over the web API is the only yes: without it what
    /// the reset comes to is said and nothing is done.
    pub agreement: Option<String>,
    /// Where it was asked.
    pub asked: AskedWhere,
}

/// Where somebody asked for a new way in to an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskedWhere {
    /// At the command line, the only place another administrator's new password is shown.
    Terminal,
    /// Over the web API.
    Surface,
}

impl Reissuing {
    /// A new way in for `name` and nothing more, asked at the command line.
    #[must_use]
    pub const fn at_the_terminal(name: String) -> Self {
        Self {
            name,
            with_code: false,
            lost: false,
            confirm: false,
            agreement: None,
            asked: AskedWhere::Terminal,
        }
    }
}
