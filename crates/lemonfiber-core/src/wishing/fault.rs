//! Why asking was not working, kept for the operator as a code of the registry's `ASKING` family.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::config::paths::ASKING_FAULTS;
use crate::error::codes::asking::{
    ALLOWANCE_UNREAD, ASK_UNTAKEN, CURATOR_UNANSWERED, HOST_UNNOTED, HOUSEHOLD_UNREAD,
    KEPT_NOWHERE, KEPT_UNWRITTEN, LIMITS_UNREAD, LOOKUP_UNANSWERED, MEMBER_UNLINKED,
    PICTURE_UNREACHED, REQUESTS_UNREACHED, SEARCH_UNANSWERED, SERVER_UNREACHED, STACK_UNREAD,
};
use crate::error::codes::wish::{NOT_READY, NOT_WORKING};
use crate::error::{Code, Problem};
use crate::instant::Instant;

/// What a member's search, ask or picture was refused as `WISH-8` or `WISH-16` for.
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
    pub(crate) const EVERY: [Self; 15] = [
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

/// The refusal as `WISH-8`, with `cause` kept for the operator.
pub(super) fn not_working(ctx: &Ctx, cause: Cause) -> Box<Problem> {
    noted(ctx, cause);
    super::refused(NOT_WORKING, "Asking isn't working right now.")
}

/// The refusal where the request service did not answer before anything was searched or asked
/// for, with `cause` kept for the operator: as `WISH-16` while it is closed to the household,
/// and as `WISH-8` otherwise.
pub(super) fn unanswered(ctx: &Ctx, cause: Cause) -> Box<Problem> {
    if !crate::seed::run::owning::requests_closed(ctx) {
        return not_working(ctx, cause);
    }
    noted(ctx, cause);
    super::refused(NOT_READY, "Asking isn't ready yet.")
}

/// `cause` kept for the operator, unless this run only says what it would do.
fn noted(ctx: &Ctx, cause: Cause) {
    if ctx.dry_run {
        return;
    }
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

/// Every cause kept, or none where nothing is or it cannot be read.
pub(crate) fn kept(ctx: &Ctx) -> Faults {
    crate::app::record::kept(crate::app::targets::beside_env(ctx, ASKING_FAULTS).as_deref())
}

#[cfg(test)]
mod tests;
