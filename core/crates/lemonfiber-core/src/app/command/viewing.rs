//! What a member asks for when they sit down to watch.

use super::Whom;
use crate::model::WITHHELD;
use crate::ports::service::HowFar;

/// What a member asks of the media server through the core: one title, what they were
/// part-way through, a grant for a device to play on, how far they got, the live TV
/// channels they may watch and their guide, a channel to watch, a title to play in a
/// browser, a subtitle flagged as wrong, the code another device shows approved and the
/// member's client saying it is in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Viewing {
    /// What one title is, as the member may see it.
    Title {
        /// Whose shelf it is read from.
        member: Whom,
        /// The title, by the identifier the shelf lists it under.
        id: String,
    },
    /// What a member was part-way through, most recent first.
    PartWay {
        /// Whose it is.
        member: Whom,
        /// How many to answer with.
        most: u32,
    },
    /// Open a session on a member's own account for one of their devices.
    Grant {
        /// The member the device plays as, by name or id.
        member: String,
        /// The id the player keeps for the device it plays on.
        device: String,
    },
    /// Record how far through one title a member is.
    Watched {
        /// The member, by name or id.
        member: String,
        /// The title or episode, by the identifier the shelf lists it under.
        id: String,
        /// How far in, and whether they finished it.
        how_far: HowFar,
    },
    /// The live TV channels a member may watch, each with the programme on it now.
    Channels {
        /// The member, by name or id.
        member: String,
    },
    /// The live TV guide a member may watch: each channel's programmes from now across
    /// the guide window.
    Guide {
        /// The member, by name or id.
        member: String,
    },
    /// Open a channel's live stream for a member, renew its passes, or close it.
    Tune {
        /// The member, by name or id.
        member: String,
        /// What is asked of the live stream.
        live: Live,
    },
    /// Where one title plays from in a member's browser, on a pass holding a session on
    /// their own account.
    Play {
        /// The member, by name or id.
        member: String,
        /// The title or episode, by the identifier the shelf lists it under.
        id: String,
        /// What the pass is made from.
        from: PlayFrom,
    },
    /// Flag the subtitle placed for one title in one language as wrong, so another is
    /// looked for.
    FlagSubtitle {
        /// The member, by name or id.
        member: String,
        /// The title or episode, by the identifier the shelf lists it under.
        id: String,
        /// The subtitle's language: an ISO 639-1 code, or the name of one of the household's
        /// subtitle languages.
        language: String,
    },
    /// Approve the code another device's own app shows, for the member's own account alone.
    ApproveDevice {
        /// The member, by name or id.
        member: String,
        /// The code the device shows.
        code: Shown,
    },
    /// Renew the member's grant to play, because their client says it is in use.
    Spoke {
        /// The member, by name or id.
        member: String,
    },
}

/// What is asked of a channel's live stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Live {
    /// Open this channel's live stream.
    Open(String),
    /// Open this channel's live stream for a member's browser, on a session opened for the
    /// browser by this device id.
    OpenInBrowser {
        /// The channel.
        channel: String,
        /// The id the browser keeps for itself.
        device: String,
    },
    /// New passes for the live stream named, which the core opened for the member.
    Renew(String),
    /// Close the live stream named.
    Stop(String),
}

/// What a browser's pass is made from.
#[derive(Clone, PartialEq, Eq)]
pub enum PlayFrom {
    /// A new session on the member's account for the browser by this device id.
    Device(String),
    /// The session the pass a browser holds seals.
    Pass(String),
}

/// Written by hand so a pass is never in what is debugged or logged.
impl std::fmt::Debug for PlayFrom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Device(device) => f.debug_tuple("Device").field(device).finish(),
            Self::Pass(_) => f.debug_tuple("Pass").field(&WITHHELD).finish(),
        }
    }
}

/// The code a device's own app shows, kept out of everything debugged or logged.
#[derive(Clone, PartialEq, Eq)]
pub struct Shown(pub String);

/// Written by hand so the code is never in what is debugged or logged.
impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Shown").field(&WITHHELD).finish()
    }
}

#[cfg(test)]
mod tests;
