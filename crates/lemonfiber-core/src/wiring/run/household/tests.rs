use super::counted;
use crate::model::MemberRequests;
use crate::ports::service::{HouseholdRequest, RequestStatus};

/// A request `member`, held under `account`, made that came to `status`.
fn asked(member: &str, account: &str, status: Option<RequestStatus>) -> HouseholdRequest {
    HouseholdRequest {
        id: 1,
        made: None,
        member: member.to_owned(),
        member_id: Some(account.to_owned()),
        kind: None,
        title_id: None,
        item: None,
        arrived: None,
        shelf_id: None,
        request_status: status,
        media_status: None,
    }
}

/// Every request already decided stays behind; one still waiting comes along, and so does
/// the owner's account with all of theirs. Two members shown under one name are counted
/// apart.
#[test]
fn each_members_decided_requests_are_counted_by_the_account_that_asked() {
    let approved = Some(RequestStatus::Approved);
    let counted = counted(&[
        asked("ana", "1", approved),
        asked("ana", "1", Some(RequestStatus::Declined)),
        asked("ana", "1", Some(RequestStatus::Pending)),
        asked("ana", "2", approved),
        asked("ben", "3", Some(RequestStatus::Pending)),
        asked("cas", "4", None),
        asked(crate::config::MEDIA_SERVER_ADMIN_USER, "5", approved),
    ]);

    let leaving = |member: &str, requests| MemberRequests {
        member: member.to_owned(),
        requests,
    };
    assert_eq!(
        counted,
        [leaving("ana", 2), leaving("ana", 1), leaving("cas", 1)]
    );
}
