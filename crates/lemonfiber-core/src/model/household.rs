//! What the household surfaces answer with.
//!
//! One of the report families the machine-readable contract is made of; they live in
//! separate files and are re-exported as one, so `crate::model::X` reads the same as it
//! always did.

use serde::Serialize;

/// One thing a household member asked for, and where it stands in their words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct MemberRequest {
    /// The reference it is named by again when somebody rules on it: the number the
    /// request service files it under (`42`), `tv-<n>` or `movies-<n>` for an ask the core
    /// keeps until it files it as the request service's owner, or `music-<n>` or
    /// `books-<n>` for an ask for music or books the core keeps itself.
    pub id: String,
    /// When it was asked for, where the request service or the core says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<crate::instant::Instant>,
    /// What it is called: from the library of the service filing it, where it has been
    /// told about it and that library could be read, and otherwise from the request
    /// service's own record of the title. Absent where neither names it.
    pub title: Option<String>,
    /// The year that title came out, where the service that named it knows one. Absent,
    /// not null, otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    /// When the title arrived on the media server, as the request service says. Absent,
    /// not null, until it is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrived: Option<crate::instant::Instant>,
    /// The identifier the media server holds the title under, which is the one the held
    /// read names it by, so a request that has arrived can be found on the shelf. Absent,
    /// not null, until it is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shelf_id: Option<String>,
    /// What kind of thing it is — a series, a film — in the household's own words.
    /// Absent where the request service names a kind this build does not know.
    pub media: Option<String>,
    /// The kind of title it asks for: a series, a film, music or books. Absent, not
    /// null, where the request service names a kind this build does not know.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<super::TitleKind>,
    /// What an ask for music or books asks for: one album or book, or a whole artist,
    /// author or series. Absent, not null, on a series or a film.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<super::TitleUnit>,
    /// Where the request stands, or absent where the request service reports a status
    /// this build does not know rather than guessing it into the nearest word.
    pub state: Option<crate::household::State>,
    /// How many whole days it has been waiting on somebody, where it is waiting at all
    /// and the service's own date could be read.
    ///
    /// Only on the ones nobody has ruled on. A request already answered has not been
    /// waiting since it was made, and a figure beside one would be counting the wrong
    /// thing.
    pub waiting_days: Option<u64>,
    /// About how much room it will want, at the quality in force.
    ///
    /// A guess and labelled as one — see [`crate::asking::Estimate`]. Absent where the
    /// request service names a kind this build does not know, since there is nothing to
    /// guess the length of.
    pub estimate: Option<crate::asking::Estimate>,
    /// Why it was turned down, where it was turned down from here.
    ///
    /// **The request service keeps none**, so this is lemonfiber's own record and is
    /// said to be — a reason presented as delivered would end the operator's job at
    /// exactly the point it begins. Absent on a request nobody has refused, and on one
    /// refused in the request service itself, where there are no words to report and
    /// inventing some would put them in somebody's mouth.
    ///
    /// Whether the words were carried to the person who asked is the record's own
    /// `told`, which is why the two travel together: what an operator does next turns
    /// on it, and a reason read without it is a reason of unknown standing.
    pub refused: Option<crate::asking::Refused>,
    /// The other members an ask the core keeps is also for, by name, where more than one
    /// member asked for it: one ask, ruled on once for all of them. Only on the
    /// household's whole list; a member's own read never names anybody else who asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_asked: Vec<String>,
}

/// What one member may watch, in the household's own words.
///
/// Read off the media server's account rather than kept here: that is where access is
/// decided, and a second copy is a copy able to disagree.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct MemberAccess {
    /// Every library, rather than a chosen few. The ordinary case.
    pub every_library: bool,
    /// The libraries they may watch where it is not every one, by the names the
    /// operator gave them — or by the server's identifiers where the library list
    /// could not be read, which a finding says.
    pub libraries: Vec<String>,
    /// The highest rating they may watch, where the operator set a limit.
    pub age_limit: Option<u32>,
    /// What that limit comes to in the certificates this media server names, in the
    /// operator's own country. Absent where no limit is set.
    pub rated: Option<crate::rating::Rated>,
    /// What becomes of content the media server has no rating for.
    ///
    /// Said either way, because an unexplained absence is the thing this answers: a
    /// restricted member missing half the library is either this setting or a defect,
    /// and an operator cannot tell which from silence.
    pub unrated: crate::ports::service::Unrated,
    /// What they are held to, in one word — including where what they may watch and
    /// what they may ask for disagree.
    pub restriction: Restriction,
    /// Whether the account administers the media server.
    pub administrator: bool,
    /// Whether the account is switched off — held, but unable to sign in.
    pub disabled: bool,
}

/// What one member is held to, in the words a household would use.
///
/// The two restrictions are one decision and two services: the media server decides
/// what may be *watched* and the request service what may be *asked for*. Setting one
/// without the other is the hole this vocabulary exists to name — a child who cannot
/// watch something but can pull it into the library has parents who set a limit and got
/// half of one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Restriction {
    /// Nothing is held back from them.
    #[default]
    Unrestricted,
    /// Held to a highest rating.
    RatingLimited,
    /// Held to some of the libraries.
    LibraryLimited,
    /// Held to both a rating and some of the libraries.
    Both,
    /// What they may watch is limited and what they may ask for is not.
    Inconsistent,
}

impl Restriction {
    /// What one member is held to, from what they may watch and what they may ask for.
    ///
    /// `approves_own` is what the request service says: whether what this person asks
    /// for arrives without anybody seeing it first. `None` where that service could not
    /// be asked — an unread answer is not a disagreement, and reporting one would send
    /// an operator looking for a defect in a service that is merely down.
    #[must_use]
    pub const fn of(access: &MemberAccess, approves_own: Option<bool>) -> Self {
        let rated = access.age_limit.is_some();
        let libraries = !access.every_library;
        if (rated || libraries) && matches!(approves_own, Some(true)) {
            return Self::Inconsistent;
        }
        match (rated, libraries) {
            (true, true) => Self::Both,
            (true, false) => Self::RatingLimited,
            (false, true) => Self::LibraryLimited,
            (false, false) => Self::Unrestricted,
        }
    }

    /// The plain phrase this reads as beside a member's name.
    #[must_use]
    pub const fn phrase(self) -> &'static str {
        match self {
            Self::Unrestricted => "nothing held back",
            Self::RatingLimited => "held to a rating",
            Self::LibraryLimited => "held to some libraries",
            Self::Both => "held to a rating and some libraries",
            Self::Inconsistent => "can ask for what they cannot watch",
        }
    }

    /// Whether this is the state the feature exists to close: one half set, one not.
    #[must_use]
    pub const fn disagrees(self) -> bool {
        matches!(self, Self::Inconsistent)
    }
}

/// Where one member's account stands.
///
/// **Switched off is its own answer rather than a flag beside another.** An account the
/// media server switched off after too many wrong passwords reads, on every other field,
/// exactly like one that works — and the person holding it has only been told their
/// password is wrong. What unlocks it is a reissue, which is the operator's to do, so the
/// operator is the one who has to be able to see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum MemberStanding {
    /// Offered, and the offer still stands: nobody has set a password yet.
    Invited,
    /// Offered, and the offer ran out before anybody claimed it. The stack takes it back
    /// within a minute. An account lemonfiber made that nobody was in is removed, where the
    /// media server tells that nobody chose a password, and still listed as this until the
    /// next invitation. Any other is switched off and kept.
    Expired,
    /// Offered, and the person refused it at its decline address. The account is kept,
    /// switched off, until the operator removes it or reissues it; no sweep takes it
    /// back as run out.
    Declined,
    /// A member, or an account nobody has claimed that is no invitation of lemonfiber's.
    #[default]
    Active,
    /// Switched off — by the operator, or by the media server after too many wrong
    /// passwords. The account and what they watched are kept, and a reissue switches
    /// it back on.
    Suspended,
}

/// One household member: who they are, what they may watch, when they were last
/// seen, and everything they have asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HouseholdMember {
    /// The member, by the name their account is held under.
    pub name: String,
    /// What they asked for, newest first.
    pub requests: Vec<MemberRequest>,
    /// What they may watch.
    pub access: MemberAccess,
    /// When the media server last saw them. Absent where nobody has ever signed in.
    pub last_seen: Option<crate::instant::Instant>,
    /// Whether somebody has set a password on the account. False is an invitation
    /// nobody has taken up, or an account lemonfiber did not offer, told apart by
    /// `standing`.
    pub claimed: bool,
    /// Where the account stands: an invitation still out or run out, a member who can
    /// sign in, or one switched off.
    pub standing: MemberStanding,
    /// What they may ask for, and what their period has left of it.
    ///
    /// Absent where the request service holds no account for them, and where it could
    /// not be asked — an unread answer is not an unlimited member, and reporting one as
    /// the other would tell an operator their quota was never applied.
    pub asking: Option<crate::model::MemberAsking>,
    /// What this member would be told, in the words they would read it in.
    ///
    /// Everything a household member is owed at the moment of asking and cannot be
    /// shown where they ask: what happens to what they ask for, what their period has
    /// left and when it makes room, what is still waiting on an answer, and what was
    /// refused and why. Written to them rather than about them, in the household's own
    /// words, so it can be handed over as it stands.
    ///
    /// Empty where there is nothing to tell them — a member the request service holds
    /// no account for has no standing to report and nothing waiting.
    pub to_hand_over: Vec<String>,
    /// How they get in, told to the operator alone.
    #[serde(flatten)]
    pub entry: super::MemberEntry,
}

/// Where people make their account, while nobody can be invited: the media server the
/// household watches from holds none of the accounts lemonfiber makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SignsInItself {
    /// Which media server it is, that people sign in there with an account made in it, and
    /// what becomes of the accounts there already are.
    pub said: String,
    /// The address a person opens, or nothing where this machine has none they could arrive
    /// at.
    pub address: Option<String>,
}

/// Who is in the household, what each may watch, and what each has asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HouseholdReport {
    /// Everybody the media server holds an account for, in name order — including
    /// those who have never asked for anything, and the invitations nobody has taken
    /// up yet.
    pub members: Vec<HouseholdMember>,
    /// Whether the household could be read at all. A false here is why the list is
    /// empty, and keeps an unread record from being mistaken for an empty house — the
    /// same honesty a trace keeps about a silence it did not hear.
    pub available: bool,
    /// What could not be read, each by the code that names it.
    pub findings: Vec<crate::error::household::Obstacle>,
    /// What else is worth the operator's attention about the household: who has used
    /// their limit, what is waiting on them, what nobody has claimed. Written for the
    /// operator alone, so a member's own reading carries none.
    pub noted: Vec<String>,
    /// What the limits on this household are and are not, where anybody carries one.
    ///
    /// Absent on a household nobody has limited, because there is no claim to be modest
    /// about. Present the moment there is one, because a parent who has set a limit is
    /// exactly the reader who might take it for a lock.
    pub filtering: Option<String>,
    /// What happens to what the household asks for where nobody chose otherwise for
    /// one person. Absent where the request service could not be asked.
    pub policy: Option<crate::asking::Policy>,
    /// What that policy allows in a period, in the words a household says it in.
    ///
    /// Absent where nothing limits the household, which is not the same as a policy
    /// that could not be read: that one leaves [`Self::policy`] absent too.
    pub allows: Option<String>,
    /// What the last restore did with the household's accounts, for as long as somebody named in
    /// it is not back. Written for the operator alone, so a member's own reading carries none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored: Option<super::HouseholdAfterRestore>,
    /// Where people make their account, while the media server chosen signs them in itself
    /// and nobody can be invited: on the operator's reading of the whole household alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signs_in_itself: Option<SignsInItself>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

#[cfg(test)]
mod tests;
