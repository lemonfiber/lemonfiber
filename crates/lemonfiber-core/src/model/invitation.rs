//! What an operator is told after offering somebody an account.

use serde::Serialize;

use crate::ports::service::TakenOut;

/// What was found where the invitation was going.
///
/// Offering somebody an account twice is a thing operators do — they forget, or the
/// first message went unanswered — and it is not a mistake to be refused. Each of
/// these is an answer, and which one it is decides what there is to say rather than
/// whether anything worked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum InvitationStanding {
    /// The account did not exist, and was made.
    Made,
    /// An invitation was already out for them, and it still stands.
    ///
    /// The same account, offered again: nothing is made, and the message to send is
    /// the one that was already true.
    Waiting,
    /// They have set a password, so they are already in the house.
    ///
    /// Nothing to claim and nothing to send. An account is not made, because the one
    /// they have is theirs and a second under a nearly identical name is how a
    /// household ends up with two of somebody.
    Joined,
    /// The account was theirs already, and its password has been taken off.
    ///
    /// **Told apart from [`Made`](Self::Made) because what the person needs to hear is
    /// different.** Nobody is being invited: they are already in the household, and the
    /// news is that the password they had has stopped working. It runs out on the same
    /// window an offer does, counted from the reset — and what is at stake if it does is
    /// larger, because the account being withdrawn is one they have watched on.
    Reset,
}

/// Whether the request service has been given an account for the household yet.
///
/// The account somebody watches with is made on the media server, and it stands on its
/// own from that moment — nothing has to be running for them to claim it. Being able
/// to *ask* for something is a second account, on a second service, and that service
/// can be down while the first is not.
///
/// So this is reported rather than made a condition of the invitation: an operator who
/// invites somebody during an outage has still invited them, and what they cannot do
/// yet is worth one line rather than a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Linked {
    /// It holds an account for everybody the media server does.
    Made,
    /// It could not be told. The media-server account stands, and the next run tells
    /// it — the service skips anybody it already knows, so nothing has to be
    /// remembered in between.
    NotYet,
    /// Nothing was tried: a rehearsal, or a stack with no request service at all.
    ///
    /// Not a failure either way, and nothing a later run would put right — which is
    /// what separates it from `NotYet`.
    NotTried,
}

/// How what an account may watch stands to what was asked for, read after it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LimitStands {
    /// The media server lets them watch what was asked for and no more.
    AsAsked,
    /// It lets them watch more than that, also after it was written once more.
    Differs,
    /// It could not be read, and what is said is what was asked for.
    NotKnown,
}

/// One part of what an account may watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LimitPart {
    /// Which libraries.
    Libraries,
    /// Up to which age.
    AgeLimit,
    /// What becomes of content with no rating.
    Unrated,
}

impl LimitPart {
    /// What it is called where it is said not to stand.
    #[must_use]
    pub const fn means(self) -> &'static str {
        match self {
            Self::Libraries => "the libraries",
            Self::AgeLimit => "the age limit",
            Self::Unrated => "what happens to content with no rating",
        }
    }
}

/// The account of an invitation that ran out and could not be taken back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct NotTakenBack {
    /// The name of the account.
    pub name: String,
    /// Whether the media server said that it can still be opened. Otherwise it did not say, and
    /// it is not known.
    pub known: bool,
}

impl NotTakenBack {
    /// That it was not, and whether somebody can still get in with it.
    #[must_use]
    pub fn said(&self) -> String {
        let (name, opens) = (&self.name, self.opens());
        format!("{name}'s invitation ran out and could not be taken back: {opens}")
    }

    /// Whether somebody can still get in with it, where that is known.
    #[must_use]
    pub const fn opens(&self) -> &'static str {
        if self.known {
            "the account can still be opened"
        } else {
            "whether the account can still be opened is not known"
        }
    }
}

/// What an invitation wrote on the account, in the household's own words.
///
/// **Said back so an absence later is explicable.** A member held to a rating who
/// cannot find half the library is either this working or a defect, and an operator
/// with nothing on record cannot tell which. So the limit, the libraries, what happened
/// to content the media server has no rating for, and whether the request service was
/// held to the same decision all travel back on the answer that applied them.
///
/// Absent where the offer set nothing at all, which is not the same as an offer that
/// set no restrictions: naming neither a library nor a limit is saying nothing about
/// access, and nothing is what gets written.
///
/// Serialised in the field names the household read uses for the same facts, rather
/// than in the invitation's own spelling: one setting named two ways across two shapes
/// is two shapes a client has to be told are about the same thing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "InvitationApplied")]
pub struct Applied {
    /// How what is said here stands to what was asked for. Absent on a rehearsal, which writes
    /// nothing.
    pub stands: Option<LimitStands>,
    /// Each part in which the media server lets them watch more than was asked for. Empty unless
    /// `stands` is `differs`.
    pub not_held: Vec<LimitPart>,
    /// Each part in which it lets them watch less than was asked for, as a server does that has
    /// only fixed ages and takes the nearest one below.
    pub narrower: Vec<LimitPart>,
    /// How far up the ratings they may watch, in the words and the certificates this
    /// media server names in the operator's own country. Absent where there is no limit.
    pub limit: Option<String>,
    /// Whether they may open every library.
    pub every_library: bool,
    /// The libraries they may open, as the media server names them, where not every one.
    pub libraries: Vec<String>,
    /// What becomes of content the media server has no rating for.
    ///
    /// Held back by default on somebody being narrowed, because a rating limit cannot
    /// decide about a thing that carries no rating. The cost is real and is why this is
    /// reported rather than assumed: some legitimate content becomes invisible to them.
    pub unrated: crate::ports::service::Unrated,
    /// Whether the request service was held to the same decision.
    ///
    /// The same three answers a link carries, and for the same reason: what somebody
    /// may *ask for* is a second service's business, and that service can be down while
    /// the media server is not. `NotTried` here is a service with no account for them
    /// yet — nothing to hold rather than a failure to hold something.
    ///
    /// On a rehearsal, what the run would do: `Made` where a request service is wired
    /// and can be asked, `NotTried` where there is none.
    pub requesting: Linked,
    /// What happens to what they ask for, in the words the household read gives a
    /// member's policy: `everything-waits` once the request service holds them.
    ///
    /// Absent where it does not hold them: no request service, or one that could not
    /// be reached.
    pub asking: Option<crate::asking::Policy>,
    /// What a limit here is, and what it is not.
    ///
    /// Carried on the answer rather than left to a document, because the reader who
    /// most needs it is the parent who has just set one.
    pub filtering: String,
}

/// One invitation, as it was just made.
///
/// Carries what the operator has to pass on and nothing else: a name to sign in with,
/// the address to sign in at, the link the app opens, the address that declines it, and
/// how long it stands. The address is the media server's, where a first password is set
/// in a browser; the link sets it through the core instead.
#[derive(Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub struct Invitation {
    /// The name they sign in as.
    pub name: String,
    /// The one address to send them.
    ///
    /// Where a *person* reaches the media server: built from what this machine is
    /// called on the network, not from either of the hosts the stack wires itself
    /// with — those resolve only on this machine or inside the stack, and an
    /// invitation carrying one sends somebody an address that cannot open.
    pub address: String,
    /// The link the companion app opens this invitation at, `lemonfiber://join` with the
    /// address, certificate fingerprint and identifier pairing names, the name to sign in
    /// as, when it lapses in seconds since the Unix epoch, and a claim token where there is
    /// an account to claim. Absent on a rehearsal, and where `unjoinable` says why.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub join: Option<String>,
    /// Why there is no join link, in words every surface can show. Absent where there is
    /// one, and on a rehearsal.
    pub unjoinable: Option<String>,
    /// What is worth knowing about the address itself, where anything is.
    ///
    /// An address that is a number is one a router can hand elsewhere, so a bookmark
    /// made from it stops working with nothing here having changed. Carried on the
    /// invitation because that is the copy somebody keeps.
    pub caution: Option<String>,
    /// How many hours it stands before it is withdrawn.
    ///
    /// Counted from when it was *offered*, which for an account whose password was
    /// taken off is the moment of the reset rather than when the account was made.
    /// What happens at the end depends on the account: one lemonfiber made that nobody has
    /// been in is removed, where the media server tells that nobody chose a password, and any
    /// other is switched off and kept.
    pub hours: i64,
    /// Invitations nobody claimed in time, removed on the way past.
    ///
    /// Reported rather than done quietly: an operator who invited somebody last
    /// week and hears nothing would otherwise have no way to learn the account is
    /// gone. On a rehearsal these are the ones that *would* be removed.
    pub withdrawn: Vec<String>,
    /// Accounts somebody had been in, or that were there before they were offered, not
    /// claimed in time and switched off on the way past rather than removed.
    ///
    /// Kept because removing one takes what they watched with it, and because one lemonfiber
    /// did not make is not its to remove. Switched off because
    /// an account with no password that anybody may still claim is the thing a window
    /// exists to close. Offering it again, or reissuing it, switches it back on. On a
    /// rehearsal these are the ones that *would* be switched off.
    pub suspended: Vec<String>,
    /// The accounts of invitations nobody claimed in time that could not be taken back. Empty on
    /// a rehearsal.
    pub not_taken_back: Vec<NotTakenBack>,
    /// Whether the account was made, or only described.
    ///
    /// A rehearsal can say the whole answer without writing any of it — the name is
    /// the one asked for, the address is the stack's, and what has run out has just
    /// been read — so the only thing separating it from the real run is this.
    pub rehearsed: bool,
    /// What was found where this was going.
    pub standing: InvitationStanding,
    /// What this offer wrote on the account, where it wrote anything.
    pub applied: Option<Applied>,
    /// Whether the request service knows about the household yet.
    ///
    /// Separate from `standing`, which is about the media-server account alone. The
    /// two can disagree — an account made while the request service was unreachable
    /// is `Made` and `NotYet` — and that disagreement is the state this reports.
    pub linked: Linked,
    /// What it hands out to get in with: the personal link, a one-time code where one was
    /// asked for, and after a reset where the person was signed out.
    #[serde(flatten)]
    pub entry: super::InvitationEntry,
}

impl std::fmt::Debug for Invitation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Invitation")
            .field("name", &self.name)
            .field("address", &self.address)
            .field("unjoinable", &self.unjoinable)
            .field("caution", &self.caution)
            .field("hours", &self.hours)
            .field("withdrawn", &self.withdrawn)
            .field("suspended", &self.suspended)
            .field("not_taken_back", &self.not_taken_back)
            .field("rehearsed", &self.rehearsed)
            .field("standing", &self.standing)
            .field("applied", &self.applied)
            .field("linked", &self.linked)
            .field("entry", &self.entry)
            .finish_non_exhaustive()
    }
}

/// How far a removal got, across the two services a household member exists on.
///
/// The media server is removed first and the request service second, because the
/// request service authenticates *through* the media server — so once the first is gone
/// they can do nothing either way, and a failure at the second leaves an account that
/// cannot sign in rather than somebody who can still watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Revoked {
    /// Both, which is what removal means.
    Everywhere,
    /// The media server only, and the request service still holds an account.
    ///
    /// They can neither watch nor ask — the account left behind signs in through the one
    /// that is gone — but something is there that should not be, and the next run of this
    /// command takes it.
    MediaServerOnly,
    /// Nothing was removed, because nothing was confirmed.
    Nothing,
}

/// What removing somebody costs, and what it did.
///
/// Read before anything is written: the whole point of the unconfirmed run is that every
/// figure here is knowable without removing anybody.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub struct HouseholdRemoval {
    /// The name their account is held under, as the media server spells it rather than
    /// as the operator typed it.
    pub name: String,
    /// Whether it was carried out, or only described pending confirmation.
    pub confirmed: bool,
    /// The name of this reading, which the removal takes as its yes.
    pub offer: String,
    /// How many of their requests go with them.
    ///
    /// **They are destroyed, not reassigned.** The request service removes them by hand
    /// so that a title still waiting goes back to being unrequested rather than pointing
    /// at nobody — so this is a count of things that will stop existing.
    pub requests: usize,
    /// Whether the request service holds an account for them at all.
    ///
    /// False where it holds none, which is nothing to revoke rather than a
    /// revocation that failed.
    pub asks_through_the_request_service: bool,
    /// How far it got.
    pub revoked: Revoked,
    /// What removing them does to their watch history, in the stack's words.
    pub watch_history: String,
    /// The host outside the stack that holds their account, where one does. What removing them
    /// does to it is said among the findings.
    pub own_account: Option<String>,
    /// What removing them does to their account where it is held.
    pub taken_out: TakenOut,
    /// What could not be done, and anything else worth the operator's attention.
    pub findings: Vec<String>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

impl HouseholdRemoval {
    /// The command that goes ahead with it, to be copied into a shell.
    #[must_use]
    pub fn going_ahead(&self) -> String {
        crate::commands::remove_on(&self.name, &self.offer)
    }
}
