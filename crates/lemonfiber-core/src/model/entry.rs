//! How somebody gets in to the household: what an invitation hands out beside the address,
//! and what the operator is told of each account.

use serde::Serialize;

use crate::instant::Instant;
use crate::ports::service::{Entered, TakenOut};

/// A place a reset signs somebody out of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SignedOutOf {
    /// The media server.
    MediaServer,
    /// lemonfiber itself.
    Lemonfiber,
    /// The service the household asks for titles at.
    RequestService,
}

/// Whether a reset signed somebody out of one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SignedOutHow {
    /// Every device is signed out there.
    SignedOut,
    /// A device that was signed in there still is.
    StillSignedIn,
    /// It could not be told.
    NotKnown,
}

/// What a reset came to at one place somebody was signed in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ResetSignedOut {
    /// Where.
    pub place: SignedOutOf,
    /// Whether they are signed out there.
    pub how: SignedOutHow,
    /// The same in words every surface can show.
    pub said: String,
}

impl ResetSignedOut {
    /// The command that ends what a device of `name`'s that is lost is still signed in to,
    /// where this place names one: to say what that comes to, or where `rehearsed` said it, to
    /// go ahead.
    #[must_use]
    pub fn for_a_lost_device(&self, name: &str, rehearsed: bool) -> Option<String> {
        if self.place != SignedOutOf::RequestService {
            return None;
        }
        match self.how {
            SignedOutHow::StillSignedIn => Some(crate::commands::reissue_lost(name, false)),
            SignedOutHow::NotKnown => Some(crate::commands::reissue_lost(name, rehearsed)),
            SignedOutHow::SignedOut => rehearsed.then(|| crate::commands::reissue_lost(name, true)),
        }
    }
}

/// Whether somebody was in an account this act made before its password stood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum EnteredBefore {
    /// Nobody was.
    Nobody,
    /// Somebody was. Everything of theirs was ended and the password set anew, so nothing of it
    /// is left.
    PutOut,
    /// The media server does not say.
    NotKnown,
}

impl EnteredBefore {
    /// What the media server `told` of an account it just made.
    #[must_use]
    pub const fn told(told: Option<Entered>) -> Self {
        match told {
            Some(Entered::Nobody) => Self::Nobody,
            Some(Entered::PutOut) => Self::PutOut,
            None => Self::NotKnown,
        }
    }

    /// The command that signs out whoever was in `name`'s account, where it is not known whether
    /// anybody was.
    #[must_use]
    pub fn to_be_sure(self, name: &str) -> Option<String> {
        (self == Self::NotKnown).then(|| crate::commands::reissue(name))
    }
}

/// What an invitation hands out for its person to get in with, beside the address they sign
/// in at afterwards.
#[derive(Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct InvitationEntry {
    /// The personal link: a page where they choose their password or decline. Whoever holds
    /// it can. Absent on a rehearsal, and for somebody already in the household.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub link: Option<String>,
    /// When the link stops being good. Absent where there is none.
    pub link_until: Option<Instant>,
    /// Whether a one-time code was asked for.
    pub with_code: bool,
    /// The one-time code, answered only to the act that asked for one.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub code: Option<String>,
    /// Whether what is typed on the link's page is encrypted on its way. Absent where there
    /// is no link.
    pub encrypted: Option<bool>,
    /// After a reset, where the person was signed out and where not. Empty otherwise.
    pub signed_out: Vec<ResetSignedOut>,
    /// The host outside the stack that holds the household's accounts, where one does: they
    /// accept with the account they have there and choose no password here, so there is no link
    /// and no code. Absent where the stack's own media server holds them.
    pub own_account: Option<String>,
    /// Whether the media server was shared with them already, not accepted yet and not by
    /// lemonfiber. That share is taken back too where they do not accept in time.
    pub shared_before: bool,
    /// Whether somebody was in the account before its password stood. For the operator, never
    /// for the person invited. Absent where this act made no account with a password.
    pub entered: Option<EnteredBefore>,
}

impl std::fmt::Debug for InvitationEntry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("InvitationEntry")
            .field("link_until", &self.link_until)
            .field("with_code", &self.with_code)
            .field("encrypted", &self.encrypted)
            .field("signed_out", &self.signed_out)
            .field("own_account", &self.own_account)
            .field("shared_before", &self.shared_before)
            .field("entered", &self.entered)
            .finish_non_exhaustive()
    }
}

/// How somebody gets in to their account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WayIn {
    /// Nobody got in yet.
    Invited,
    /// With a password of their own.
    Password,
    /// With a one-time code, no password being chosen.
    Code,
    /// With the name alone: the account opens without a password.
    Open,
    /// It could not be told.
    NotKnown,
}

/// Where somebody chose their password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ChosenAt {
    /// On the page their personal link opened.
    Page,
    /// In the app.
    App,
    /// At the media server.
    MediaServer,
}

/// When and where somebody chose their password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct PasswordChosen {
    /// When.
    pub at: Instant,
    /// Where.
    pub by: ChosenAt,
}

/// How the lock on somebody's account stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LockedHow {
    /// No password opens the account until the lock is over.
    Held,
    /// Somebody switched the account off while it was locked, so it stays off.
    LeftOff,
    /// The account stays off, because who switched it off could not be told.
    NotTold,
}

/// A lock the media server put on somebody's account for wrong passwords.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct MemberLocked {
    /// When it was locked.
    pub at: Instant,
    /// Until when no password opens it.
    pub until: Instant,
    /// How the lock stands.
    pub standing: LockedHow,
    /// The same in words every surface can show, holding no moment.
    pub said: String,
}

/// How one member gets in, as only the operator is told it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct MemberEntry {
    /// How they get in. Absent in a member's own reading, and with all that goes with it where
    /// their account is held outside the stack.
    pub way_in: Option<WayIn>,
    /// The same in words every surface can show, holding no moment: each is in its own field.
    pub way_said: Option<String>,
    /// When and where they chose their password, where that is recorded.
    pub chosen: Option<PasswordChosen>,
    /// When somebody signed in with their one-time code, where one was used.
    pub code_used: Option<Instant>,
    /// When they were invited or reset, while that stands open.
    pub invited_at: Option<Instant>,
    /// Until when their link is good, or was.
    pub link_until: Option<Instant>,
    /// When the doctor last tried the account, where what is said rests on that try.
    pub tried_at: Option<Instant>,
    /// The lock on their account, where it is locked or was left off.
    pub locked: Option<MemberLocked>,
    /// The host outside the stack that holds their account, where one does.
    pub own_account: Option<String>,
    /// Whether they accepted what was shared with that account. Absent where the stack's own
    /// media server holds it.
    pub accepted: Option<bool>,
    /// What taking them out of the household does to their account where it is held. Absent in
    /// a member's own reading.
    pub taken_out: Option<TakenOut>,
}

#[cfg(test)]
mod tests;
