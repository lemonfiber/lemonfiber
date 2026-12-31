//! What the core asks of a contract that came after its first minor, in one table: the
//! operation asked, the minor it or a field of it came at, and what the core does without it.
//!
//! A service names the minor of each contract it answers, minor `0` where it names none. A
//! service may refuse an operation for good, so one it does not reach is left out, with every
//! field of it, and no minor is asked for its sake. A field the core refuses an act without is
//! what makes it ask for a minor, and one it leaves out and goes on without does not.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::indexer::search;
use lemonfiber_contract::capabilities::invite::decline;
use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::release::announce;
use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_contract::capabilities::subtitles::fetch;
use lemonfiber_contract::capabilities::torrent::crossseed;
use lemonfiber_contract::offering::Offered;

use super::{Command, Ctx, Viewing};
use crate::ports::service::{
    COMPLETED_FROM, PROTOCOL_AND_REMOVAL_FROM, REKEYED_FROM, SUBTITLE_TEXT_IDS,
};
use crate::wiring::{Filler, Fillers};

/// What of an operation came at a minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// The operation itself, which is not asked of a service not reaching it.
    Whole,
    /// A field of what it is asked, by name, without which the act is refused or not done.
    Field(&'static str),
    /// A field of what it is asked, by name, which is left out of what is asked of a service
    /// not reaching it.
    Spare(&'static str),
}

/// Something the core asks of a contract that came after its first minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needed {
    /// The capability whose contract holds it.
    pub capability: &'static str,
    /// The contract's major.
    pub major: u32,
    /// The minor it came at.
    pub from: u32,
    /// The operation.
    pub operation: &'static str,
    /// What of the operation came then.
    pub came: Came,
}

/// The operation `operation` of `capability` at `major`, which came at minor `from`.
const fn whole(capability: &'static str, major: u32, from: u32, operation: &'static str) -> Needed {
    Needed {
        capability,
        major,
        from,
        operation,
        came: Came::Whole,
    }
}

impl Needed {
    /// The field `name` of the operation, without which the act is refused or not done.
    const fn field(mut self, name: &'static str) -> Self {
        self.came = Came::Field(name);
        self
    }

    /// The field `name` of the operation, left out where a service does not reach it.
    const fn spare(mut self, name: &'static str) -> Self {
        self.came = Came::Spare(name);
        self
    }
}

/// The password an account is offered with.
pub(crate) const PASSWORDS: Needed =
    whole(source::CAPABILITY, source::MAJOR, 3, "invite").field("password");
/// The sealed password an invitation carries, and which media server it is acted on.
pub(crate) const LINKS: Needed =
    whole(decline::CAPABILITY, decline::MAJOR, 1, "apply_invitations").field("code");
/// Which accounts were there before an invitation, and whose locks may be taken over.
pub(crate) const TOLD_WHOSE: Needed =
    whole(decline::CAPABILITY, decline::MAJOR, 2, "apply_invitations").field("keep");
/// Ending every session.
pub(crate) const ENDS_SESSIONS: Needed =
    whole(intake::CAPABILITY, intake::MAJOR, 4, "end_sessions");
/// A curator's id as text.
pub(crate) const TEXT_IDS: Needed =
    whole(fetch::CAPABILITY, fetch::MAJOR, SUBTITLE_TEXT_IDS, "fetch").field("id");
/// The folder a download client's completed downloads land in.
pub(crate) const COMPLETED: Needed = whole(
    curate::CAPABILITY,
    curate::MAJOR,
    COMPLETED_FROM,
    "register_download_client",
)
.spare("completed");
/// Every enabled indexer's feed.
pub(crate) const FEEDS: Needed = whole(search::CAPABILITY, search::MAJOR, 2, "feeds");
/// Registering an indexer.
pub(crate) const ADDING: Needed = whole(search::CAPABILITY, search::MAJOR, 3, "add_indexer");
/// Writing a changed key over an indexer's own.
pub(crate) const REKEYS: Needed = whole(
    search::CAPABILITY,
    search::MAJOR,
    REKEYED_FROM,
    "add_indexer",
)
.field("rekey");
/// An indexer's protocol.
pub(crate) const PROTOCOL: Needed = whole(
    search::CAPABILITY,
    search::MAJOR,
    PROTOCOL_AND_REMOVAL_FROM,
    "add_indexer",
)
.field("protocol");
/// Taking an indexer back out.
pub(crate) const REMOVING: Needed = whole(
    search::CAPABILITY,
    search::MAJOR,
    PROTOCOL_AND_REMOVAL_FROM,
    "remove_indexer",
);
/// Opting the account a part is claimed through out of what the outside service collects.
pub(crate) const OPTING: Needed = whole(claim::CAPABILITY, claim::MAJOR, 2, "opt_out");
/// Letting a device in by the code it shows.
pub(crate) const APPROVING: Needed = whole(serve::CAPABILITY, serve::MAJOR, 9, "approve_code");
/// What is played on a media server.
pub(crate) const SESSIONS: Needed = whole(serve::CAPABILITY, serve::MAJOR, 11, "sessions");
/// When each account last played a title.
pub(crate) const LAST_PLAYED: Needed = whole(serve::CAPABILITY, serve::MAJOR, 12, "last_played");
/// Searching for one item the torrent client holds, and testing with a file.
pub(crate) const TESTS_MATCHES: Needed =
    whole(crossseed::CAPABILITY, crossseed::MAJOR, 1, "test_match");
/// Testing a known line of a tracker.
pub(crate) const TESTS_LINES: Needed = whole(announce::CAPABILITY, announce::MAJOR, 1, "test_line");

/// Everything the core asks of a contract that came after its first minor.
pub const NEEDED: [Needed; 17] = [
    PASSWORDS,
    LINKS,
    TOLD_WHOSE,
    ENDS_SESSIONS,
    TEXT_IDS,
    COMPLETED,
    FEEDS,
    ADDING,
    REKEYS,
    PROTOCOL,
    REMOVING,
    OPTING,
    APPROVING,
    SESSIONS,
    LAST_PLAYED,
    TESTS_MATCHES,
    TESTS_LINES,
];

/// What the core asks of a service speaking `spoken`, stating it offers `offered` of it where it
/// states anything: the lowest minor, `0` where all it needs came with the major, and
/// everything it goes without there.
pub(crate) fn asked(
    spoken: lemonfiber_contract::Declared<'_>,
    offered: Option<&Offered>,
) -> (u32, Vec<Needed>) {
    let (lacked, needed): (Vec<Needed>, Vec<Needed>) = NEEDED
        .into_iter()
        .filter(|one| one.capability == spoken.capability && one.major == spoken.major)
        .partition(|one| {
            let unasked = NEEDED.iter().any(|gate| {
                gate.came == Came::Whole
                    && (gate.capability, gate.major, gate.operation)
                        == (one.capability, one.major, one.operation)
                    && gate.from > spoken.minor
            }) || offered
                .is_some_and(|offered| !offered.operations.contains(one.operation));
            unasked || (matches!(one.came, Came::Spare(_)) && one.from > spoken.minor)
        });
    (
        needed
            .iter()
            .filter(|one| matches!(one.came, Came::Field(_)))
            .map(|one| one.from)
            .max()
            .unwrap_or_default(),
        lacked
            .into_iter()
            .filter(|one| !matches!(one.came, Came::Field(_)))
            .collect(),
    )
}

impl Needed {
    /// How a standing names its operation: `capability@major/operation`.
    #[must_use]
    pub fn named(&self) -> String {
        format!(
            "{}/{}",
            lemonfiber_contract::spoken(self.capability, self.major),
            self.operation
        )
    }

    /// Whether a service declaring `minor` for its contract reaches it.
    pub(crate) fn reached_at(&self, minor: Option<u32>) -> bool {
        minor.is_some_and(|minor| minor >= self.from)
    }

    /// The minor `filler` declares for its contract, where it speaks it.
    pub(crate) fn declared_by(&self, filler: &Filler) -> Option<u32> {
        filler.declares(self.capability, self.major)
    }

    /// Whether `filler` speaks its contract at a minor reaching it.
    pub(crate) fn met_by(&self, filler: &Filler) -> bool {
        self.reached_at(self.declared_by(filler))
    }

    /// Whether `filler` speaks its contract at a minor from before it. One not asked over that
    /// contract is not.
    pub(crate) fn before_it(&self, filler: &Filler) -> bool {
        self.declared_by(filler)
            .is_some_and(|minor| minor < self.from)
    }

    /// That a service called `name` speaks its contract at a minor from before it.
    pub(crate) fn before_said(&self, name: &str) -> String {
        format!(
            "{name} speaks {} below minor {}",
            self.capability, self.from
        )
    }

    /// Whether the service `fillers` asks over its contract declares a minor reaching it.
    pub(crate) fn met_among(&self, fillers: &Fillers) -> bool {
        self.reached_at(crate::app::targets::declared(
            fillers,
            self.capability,
            self.major,
        ))
    }
}

/// What brings `filler` to a later minor: the update of the plugin that brought it.
pub(crate) fn updated(filler: &Filler) -> String {
    format!(
        "lemonfiber plugin update {}",
        filler.brought_by().unwrap_or(&filler.id)
    )
}

impl Command {
    /// The operation this command asks that its contract gained after its first minor.
    #[must_use]
    pub const fn needed_operation(&self) -> Option<Needed> {
        match self {
            Command::Viewing(Viewing::ApproveDevice { .. }) => Some(APPROVING),
            _ => None,
        }
    }
}

/// Each operation of the table that the service asked for it on `ctx`'s machine
/// declares a minor reaching, as [`Needed::named`] names it.
pub(crate) fn reached(ctx: &Ctx) -> Vec<String> {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Vec::new();
    };
    reached_by(&crate::app::targets::fillers_here(ctx, &manifest))
}

/// Each operation here that the service `fillers` asks for it declares a minor reaching.
fn reached_by(fillers: &Fillers) -> Vec<String> {
    NEEDED
        .iter()
        .filter(|needed| needed.came == Came::Whole && needed.met_among(fillers))
        .map(Needed::named)
        .collect()
}

#[cfg(test)]
mod tests;
