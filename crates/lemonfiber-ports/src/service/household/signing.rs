//! Signing in to an account of the household: whom it proved, by a code an outside service
//! issues, and whether an account opens without a password.

use crate::instant::Instant;

/// Who a sign-in proved somebody to be, and the access the server granted for it.
///
/// Both, because the second is what a session is held against: the id says whose
/// session it is, and the access is what the server takes back when the password it
/// was proved with changes.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Signed {
    /// The id the server files the account under.
    pub id: String,
    /// The access the server granted this sign-in.
    pub token: String,
}

impl std::fmt::Debug for Signed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Signed")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// A code the outside service holding the source's accounts issued for one device to sign
/// in by, which the member approves there.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SignInCode {
    /// What [`super::Household::signed_by_code`] is asked with to learn whom the code proved.
    pub id: String,
    /// The code the member enters where they approve it.
    pub code: String,
    /// Where the member approves the code.
    pub approve_at: String,
    /// When the code lapses.
    pub lapses_at: Instant,
}

/// Whether an account opens without a password, as signing in to it once told.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "told", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Opening {
    /// It opens without one: anybody who knows its name can sign in.
    Opens,
    /// It asks for one.
    Asks,
    /// It was not tried, or the try told nothing.
    Untried {
        /// Why not.
        because: Untried,
    },
}

/// Why it was not told whether an account opens without a password.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Untried {
    /// It is switched off.
    Off,
    /// It is locked after too many wrong passwords.
    Locked,
    /// It is closed so that no password opens it.
    Closed,
    /// An outside service answers its sign-in.
    Outside {
        /// The name the server has for that service.
        by: String,
    },
    /// Anything else.
    Unclear {
        /// What, in words an operator reads.
        why: String,
    },
}

impl std::fmt::Display for Untried {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Off => formatter.write_str("it is switched off"),
            Self::Locked => formatter.write_str("it is locked after too many wrong passwords"),
            Self::Closed => formatter.write_str("it is closed, so no password opens it"),
            Self::Outside { by } => write!(formatter, "{by} answers its sign-in"),
            Self::Unclear { why } => formatter.write_str(why),
        }
    }
}

#[cfg(test)]
mod tests;
