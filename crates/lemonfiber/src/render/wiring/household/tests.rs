use lemonfiber_core::model::{MemberRequests, RequestsLeft};
use lemonfiber_core::wiring::{Apis, Instead, Unfilled};

use super::super::substituted;
use super::super::tests::substituting;

/// Ombi's ask on a media server it does not sign a household in through, with `instead`.
fn parted(instead: Vec<Instead>) -> Unfilled {
    Unfilled {
        by: "ombi".to_owned(),
        capability: "identity.source".to_owned(),
        native: Some(Apis::one("jellyfin")),
        files: None,
        media_types: Vec::new(),
        instead: Some(instead),
    }
}

/// **That nobody can ask is the first thing said**, with the commands that cure it, and it is
/// not said again as an ask nothing fills.
#[test]
fn that_nobody_can_ask_comes_before_anything_else() {
    let way = Instead {
        capability: "request.intake".to_owned(),
        service: "seerr-adapter".to_owned(),
    };
    let said = substituted(&substituting(false, vec![parted(vec![way])])).text();

    assert!(
        said.trim_start()
            .starts_with("Nobody in the household could ask for anything after this."),
        "{said}"
    );
    assert!(
        said.contains("ombi signs them in through jellyfin, and the media server chosen"),
        "{said}"
    );
    assert!(
        said.contains("lemonfiber wiring fill request.intake seerr-adapter"),
        "{said}"
    );
    assert!(!said.contains("nothing filling"), "{said}");

    let made = substituted(&substituting(true, vec![parted(Vec::new())])).text();
    assert!(
        made.contains("Nobody in the household can ask for anything now."),
        "{made}"
    );
    assert!(made.contains("that fits is installed"), "{made}");
}

#[test]
fn a_request_service_that_does_not_say_is_said_not_to() {
    let mut report = substituting(false, Vec::new());
    report.sign_in_unknown = Some("Ombi".to_owned());

    let said = substituted(&report).text();

    assert!(
        said.contains("It is not known whether the household can sign in to Ombi"),
        "{said}"
    );
}

/// Each member is named with how many stay behind; not known and nobody are told apart.
#[test]
fn what_stays_behind_is_said_member_by_member() {
    let leaving = |members| {
        let mut report = substituting(false, Vec::new());
        report.requests_left = Some(RequestsLeft { members });
        substituted(&report).text()
    };
    let one = |member: &str, requests| MemberRequests {
        member: member.to_owned(),
        requests,
    };

    let said = leaving(Some(vec![one("ana", 3), one("ben", 1)]));
    assert!(said.contains("ana — 3 requests"), "{said}");
    assert!(said.contains("ben — 1 request\n"), "{said}");
    assert!(leaving(None).contains("is not known"));
    assert!(!leaving(Some(Vec::new())).contains("requests"));
}
