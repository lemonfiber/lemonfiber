use super::{counted, moved};
use crate::model::MemberRequests;
use crate::ports::service::{HouseholdRequest, RequestStatus};
use crate::wiring::{Along, Substitution};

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

/// A choice of `server` for `capability` in the place of `was`, taking `along` with it.
fn choosing(capability: &str, was: Option<&str>, along: &[Along]) -> Substitution {
    Substitution {
        capability: capability.to_owned(),
        was: was.map(str::to_owned),
        now: "server".to_owned(),
        asked_by: Vec::new(),
        along: along.to_vec(),
        leaves_unfilled: Vec::new(),
        leaves_behind: Vec::new(),
        stops: Vec::new(),
        starts: Vec::new(),
        stops_called: Vec::new(),
        starts_called: Vec::new(),
        setting: String::new(),
        why: None,
    }
}

/// **The household moves where what it signs in through changes**, chosen by itself or taken along
/// with the media server, and from nowhere where nothing filled it.
#[test]
fn a_choice_moves_the_household_by_itself_or_along_with_the_media_server() {
    let along = |was: Option<&str>| Along {
        capability: "identity.source".to_owned(),
        was: was.map(str::to_owned),
        called: "Server".to_owned(),
    };
    for (capability, was, along, moves) in [
        ("identity.source", Some("former"), vec![], Some(true)),
        ("identity.source", None, vec![], Some(false)),
        ("media.serve", None, vec![along(Some("former"))], Some(true)),
        (
            "media.serve",
            Some("former"),
            vec![along(None)],
            Some(false),
        ),
        ("media.serve", Some("former"), vec![], None),
        ("request.intake", Some("former"), vec![], None),
    ] {
        let choice = choosing(capability, was, &along);
        assert_eq!(moved(&choice), moves, "{choice:?}");
    }
}
