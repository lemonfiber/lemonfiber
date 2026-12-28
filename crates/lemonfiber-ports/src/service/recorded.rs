//! What a media server's own record says happened to an account.

use crate::instant::Instant;

/// One account whose password was changed, as the media server recorded it happening.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct PasswordChanged {
    /// The account it is about, matching a [`Member::id`](super::Member::id).
    pub member: String,
    /// When, where the server's record says.
    pub at: Option<Instant>,
}

/// What the media server's own record says of passwords changed since a moment.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct PasswordsChanged {
    /// Whether the record reaches back to before that moment. Where it does not, an account
    /// missing from the list may have had its password changed all the same.
    pub reaches_back: bool,
    /// Every change the record still holds.
    pub changed: Vec<PasswordChanged>,
}

/// When one account was made, as the media server recorded it happening.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Invited {
    /// The account it is about, matching a [`Member::id`](super::Member::id).
    pub member: String,
    /// When it was made, where the server's record says.
    #[serde(
        default,
        deserialize_with = "crate::instant::until_adapters_answer_integers"
    )]
    pub at: Option<Instant>,
}
