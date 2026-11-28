//! Why asking was not working, kept for the operator and for nobody else.
//!
//! **One code per cause, and nothing else.** Every failure a member's search, ask or picture
//! is refused as `WISH-8` for is one [`Cause`], and each cause is a code of the registry's
//! `ASKING` family. What is kept is that code, how many times it happened and when last.
//! An upstream error can carry an address holding a key, a header or the body of an answer,
//! so none of what it says is read, kept or written anywhere.
//!
//! **The member is told what they were told before.** The refusal stays `WISH-8` with its
//! household sentence; the cause goes only where the operator reads it, which is
//! `lemonfiber doctor`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::config::paths::ASKING_FAULTS;
use crate::error::codes::asking::{
    ALLOWANCE_UNREAD, ASK_UNHELD, ASK_UNTAKEN, CURATOR_UNANSWERED, HOST_UNNOTED, HOUSEHOLD_UNREAD,
    KEPT_NOWHERE, KEPT_UNWRITTEN, LIMITS_UNREAD, LOOKUP_UNANSWERED, MEMBER_UNLINKED,
    PICTURE_UNREACHED, REQUESTS_UNREACHED, SEARCH_UNANSWERED, SERVER_UNREACHED, STACK_UNREAD,
};
use crate::error::{Code, Problem};
use crate::instant::Instant;

/// What a member's search, ask or picture was refused as `WISH-8` for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    /// The stack's description could not be read.
    StackUnread,
    /// There is nowhere configured to keep the household's asks.
    KeptNowhere,
    /// The request service could not be reached as its owner.
    RequestsUnreached,
    /// The media server could not be reached.
    ServerUnreached,
    /// The media server did not list the household.
    HouseholdUnread,
    /// The member's limits could not be read.
    LimitsUnread,
    /// What the member may still ask for could not be read.
    AllowanceUnread,
    /// The request service did not answer a search.
    SearchUnanswered,
    /// The request service did not answer a title's lookup.
    LookupUnanswered,
    /// The request service did not take an ask.
    AskUntaken,
    /// The request service took an ask and neither approved it nor held it for approval.
    AskUnheld,
    /// The member's account at the request service could not be linked or found.
    MemberUnlinked,
    /// An ask could not be written down where the household's asks are kept.
    KeptUnwritten,
    /// The curator for music or books did not answer.
    CuratorUnanswered,
    /// A title's picture could not be reached.
    PictureUnreached,
    /// The host a picture lies at could not be noted in the account of what leaves.
    HostUnnoted,
}

impl Cause {
    /// Every cause, in the order of their codes.
    pub(crate) const EVERY: [Self; 16] = [
        Self::StackUnread,
        Self::KeptNowhere,
        Self::RequestsUnreached,
        Self::ServerUnreached,
        Self::HouseholdUnread,
        Self::LimitsUnread,
        Self::AllowanceUnread,
        Self::SearchUnanswered,
        Self::LookupUnanswered,
        Self::AskUntaken,
        Self::AskUnheld,
        Self::MemberUnlinked,
        Self::KeptUnwritten,
        Self::CuratorUnanswered,
        Self::PictureUnreached,
        Self::HostUnnoted,
    ];

    /// The code the registry declares for this cause.
    pub(crate) const fn code(self) -> Code {
        match self {
            Self::StackUnread => STACK_UNREAD,
            Self::KeptNowhere => KEPT_NOWHERE,
            Self::RequestsUnreached => REQUESTS_UNREACHED,
            Self::ServerUnreached => SERVER_UNREACHED,
            Self::HouseholdUnread => HOUSEHOLD_UNREAD,
            Self::LimitsUnread => LIMITS_UNREAD,
            Self::AllowanceUnread => ALLOWANCE_UNREAD,
            Self::SearchUnanswered => SEARCH_UNANSWERED,
            Self::LookupUnanswered => LOOKUP_UNANSWERED,
            Self::AskUntaken => ASK_UNTAKEN,
            Self::AskUnheld => ASK_UNHELD,
            Self::MemberUnlinked => MEMBER_UNLINKED,
            Self::KeptUnwritten => KEPT_UNWRITTEN,
            Self::CuratorUnanswered => CURATOR_UNANSWERED,
            Self::PictureUnreached => PICTURE_UNREACHED,
            Self::HostUnnoted => HOST_UNNOTED,
        }
    }
}

/// How often one cause was kept, and when last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kept {
    /// How many times it was kept.
    pub(crate) times: u64,
    /// When it was kept last.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub(crate) last: Instant,
}

/// Every cause kept, by its code.
pub(crate) type Faults = BTreeMap<String, Kept>;

/// The refusal as `WISH-8`, with `cause` kept for the operator first, unless this run only
/// says what it would do.
pub(super) fn not_working(ctx: &Ctx, cause: Cause) -> Box<Problem> {
    if !ctx.dry_run {
        let mut faults = kept(ctx);
        let code = cause.code().as_str().to_owned();
        let times = faults.get(&code).map_or(0, |was| was.times);
        faults.insert(
            code,
            Kept {
                times: times.saturating_add(1),
                last: ctx.stamp(),
            },
        );
        crate::app::record::keep_beside(ctx, ASKING_FAULTS, &faults);
    }
    super::refused(
        crate::error::codes::wish::NOT_WORKING,
        "Asking isn't working right now.",
    )
}

/// Every cause kept, or none where nothing is or it cannot be read.
pub(crate) fn kept(ctx: &Ctx) -> Faults {
    crate::app::record::kept(crate::app::targets::beside_env(ctx, ASKING_FAULTS).as_deref())
}

#[cfg(test)]
mod tests;
