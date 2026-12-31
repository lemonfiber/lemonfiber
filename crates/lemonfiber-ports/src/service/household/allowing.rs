//! What one account of the household may watch: what is chosen for it, and what it carries.

/// What is to happen to content the media server has no rating for.
///
/// A choice rather than a default, because a great deal of content carries no rating
/// and either answer is wrong for somebody: holding it back makes legitimate content
/// invisible, and letting it through lets through the one thing nobody vetted.
///
/// Spelled `HeldBack` and `LetThrough` rather than blocked and allowed, because
/// [`Allowed`] is the shape this sits on and a field called `unrated: Allowed` would
/// read as the opposite of what it is.
///
/// A word rather than a flag on both the read and the write, so the setting is named
/// the same in the answer that reports it as in the call that made it — and so neither
/// [`Access`] nor the report built from it becomes a row of four unlabelled booleans.
///
/// Letting it through is the default because it is the media server's: a new account
/// is made holding nothing back, so that is the state an account is found in rather
/// than a decision anybody took.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    schemars::JsonSchema,
    serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Unrated {
    /// Content with no rating is held back.
    HeldBack,
    /// Content with no rating is let through.
    #[default]
    LetThrough,
}

/// What one household member is to be allowed to watch.
///
/// The half of [`Access`] an operator chooses. The other two things an account carries
/// — whether it administers the server, and whether it is switched off — are not
/// offered alongside these: the first is what this program signs in as, and the second
/// is a state an account is put into rather than one it is made in. A shape holding all
/// five would be a call able to make somebody an administrator by way of setting an age
/// limit.
///
/// **Each field is a change or the absence of one**, and the absence leaves what the
/// account already carries exactly as it is. An operator who set an age limit said
/// nothing about libraries, and a call that wrote a value for what nobody mentioned
/// would widen an account back to every library on its way to narrowing what may be
/// watched on it. So there is deliberately nothing here that says "every library" or
/// "no limit": naming neither is saying nothing, which on a new account is the media
/// server's own opening state and on an existing one is what its household chose.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Allowed {
    /// The libraries chosen, by the server's own identifier.
    ///
    /// `None` leaves what the account already opens as it is.
    pub libraries: Option<Vec<String>>,
    /// The highest rating they may watch.
    ///
    /// `None` leaves the limit the account already has as it is.
    pub age_limit: Option<u32>,
    /// What is to happen to content the server has no rating for.
    ///
    /// `None` leaves what the account already does with it as it is.
    pub unrated: Option<Unrated>,
}

/// What one household member may watch.
///
/// Read off the account rather than stored here: the media server is where access is
/// decided, so anything written down would be a second copy able to disagree with it.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Access {
    /// Every library the server holds, rather than a chosen few.
    ///
    /// True is the ordinary case and the one an operator does not have to think
    /// about; where it is false, `libraries` says which.
    pub every_library: bool,
    /// The libraries chosen, by the server's own identifier, where not every one.
    pub libraries: Vec<String>,
    /// The highest rating they may watch, where the operator set a limit.
    pub age_limit: Option<u32>,
    /// What becomes of content the server has no rating for.
    ///
    /// The server keeps this as the list of kinds of unrated thing to hold back, and
    /// what a household means by it is all of them or none — so it is read as the one
    /// answer that question actually has.
    pub unrated: Unrated,
    /// Whether this account administers the server.
    pub administrator: bool,
    /// Whether the account is switched off — held, but unable to sign in.
    pub disabled: bool,
}

/// Whether somebody was in an account that was just made before its password stood.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Entered {
    /// Nobody was.
    Nobody,
    /// Somebody was, everything of theirs was ended, and the password was set anew.
    PutOut,
}

/// What taking somebody out of the household does to their account where it is held.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum TakenOut {
    /// The account is deleted.
    Deleted,
    /// Only its access ends, and the account stays its person's.
    Kept,
    /// It cannot be told.
    #[default]
    NotKnown,
}

impl TakenOut {
    /// Whether it cannot be told, which is what an answer without it means.
    #[must_use]
    pub const fn is_not_known(&self) -> bool {
        matches!(self, Self::NotKnown)
    }
}
