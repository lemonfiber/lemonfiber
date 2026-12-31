//! Who a request proved itself to be, as the guard and every route past it read it.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::response::Response;
use lemonfiber_core::app::admitting::{Caller as Admitted, Calling};
use lemonfiber_core::app::Ctx;
use lemonfiber_core::keys::Scope;

use crate::refusal::Refusal;

/// What the guard learned when somebody knocked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Knocking {
    /// Proved to be this caller.
    Known(Caller),
    /// Proved nothing this run admits, or an identity that no longer stands.
    Nobody,
    /// Could not be established, which is not the same as nobody.
    Unconfirmed,
    /// Cannot be established while the media server is being changed for another.
    Changing,
    /// A key arrived while wrong answers have earned a wait; how many seconds are left.
    Held(u64),
    /// A key arrived from another machine over a connection its pin does not verify.
    Exposed,
}

impl From<Calling> for Knocking {
    fn from(calling: Calling) -> Self {
        match calling {
            Calling::Known { caller } => Self::Known(caller.into()),
            Calling::Nobody => Self::Nobody,
            Calling::Unconfirmed => Self::Unconfirmed,
            Calling::Changing => Self::Changing,
            Calling::Held { retry_after } => Self::Held(retry_after),
            Calling::Exposed => Self::Exposed,
        }
    }
}

/// A key a request carried, as far as what it may do turns on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyed {
    /// What the operator called it.
    pub name: String,
    /// What it admits.
    pub scope: Scope,
}

/// Who a request proved itself to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// Whoever holds the per-run token this machine's terminal was given.
    Machine,
    /// The operator, on a session opened with the machine's password.
    Operator,
    /// A household member, by the id the media server files them under.
    Member(String),
    /// A program, on a key.
    Key(Keyed),
}

impl From<Admitted> for Caller {
    fn from(caller: Admitted) -> Self {
        match caller {
            Admitted::Operator => Self::Operator,
            Admitted::Member { id } => Self::Member(id),
            Admitted::Key { name, scope } => Self::Key(Keyed { name, scope }),
        }
    }
}

impl Caller {
    /// The household member this caller acts as, where it acts as one.
    #[must_use]
    pub fn member(&self) -> Option<&str> {
        match self {
            Self::Member(id) => Some(id),
            Self::Key(keyed) => keyed.scope.member(),
            Self::Machine | Self::Operator => None,
        }
    }

    /// Whether this caller may read the lines the services wrote: whoever runs the machine,
    /// and a program on a key whose scope reads the logs.
    #[must_use]
    pub fn reads_the_logs(&self) -> bool {
        match self {
            Self::Machine | Self::Operator => true,
            Self::Member(_) => false,
            Self::Key(keyed) => keyed.scope.logs().is_some(),
        }
    }
}

/// `ctx` as this caller's own run: spoken by the household member they are, where they carry
/// a session that member signed in to. A key for a member was handed to a program, by the
/// operator too, so it speaks as nobody.
#[must_use]
pub(crate) fn speaking(ctx: &Ctx, caller: &Caller) -> Ctx {
    let member = match caller {
        Caller::Member(id) => Some(id.clone()),
        Caller::Machine | Caller::Operator | Caller::Key(_) => None,
    };
    ctx.clone().spoken_by(member)
}

impl<S: Send + Sync> FromRequestParts<S> for Caller {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Self>()
            .cloned()
            .ok_or_else(|| Refusal::NotAdmitted.answered())
    }
}

#[cfg(test)]
mod tests;
