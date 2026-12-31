use super::super::{withheld, withheld_text, REDACTED};
use super::without_invitations;

/// A secret as an invitation's address holds one, broken up as no rule about keys would see.
const SECRET: &str = "Ab-c_9dE-f_3Gh-i_4Jk-l_5Mn-o_6Pq-r_7St-u_8";

/// Every way a service may write the address it was asked for, or was sent from.
fn written() -> Vec<String> {
    vec![
        format!("handler failed [192.0.2.7:4312 - /invitation/{SECRET}]: nil"),
        format!("GET /invitation/{SECRET} HTTP/1.1"),
        format!("GET /invitation/{SECRET}/password?again=1 HTTP/1.1"),
        format!("from http://192.0.2.4:5056/invitation/{SECRET}, sent on"),
        format!("https://invited.home.example/Invitation/{SECRET}#top"),
        format!(r#"{{"level":"error","request":{{"uri":"/invitation/{SECRET}"}}}}"#),
        format!(r#"{{"uri":"\/invitation\/{SECRET}\/decline"}}"#),
        format!("next=%2Finvitation%2F{SECRET}%2Fpassword"),
        format!("/invitation/{SECRET} led to /invitation/{SECRET}/decline"),
    ]
}

/// Every address of an invitation loses its secret and nothing else of the line, and a second
/// pass changes nothing.
#[test]
fn an_invitations_address_loses_its_secret_wherever_it_is_written() {
    for line in written() {
        let shown = without_invitations(&line, "<withheld>");
        assert!(!shown.contains(SECRET), "{shown}");
        assert!(shown.contains("<withheld>"), "{shown}");
        assert_eq!(without_invitations(&shown, "<withheld>"), shown);

        let prose = withheld(&line);
        assert!(!prose.contains(SECRET), "{prose}");
        assert_eq!(withheld(&prose), prose);
    }
    assert_eq!(
        without_invitations(&format!("GET /invitation/{SECRET}/decline 200"), REDACTED),
        format!("GET /invitation/{REDACTED}/decline 200")
    );
    let lines = format!("one\nGET /invitation/{SECRET} 200\nthree");
    assert_eq!(
        withheld_text(&lines),
        format!("one\nGET /invitation/{REDACTED} 200\nthree")
    );
}

/// What names an invitation and holds no secret is shown as it was written.
#[test]
fn what_holds_no_secret_of_an_invitation_is_kept() {
    for kept in [
        "",
        "the invitation page answered",
        "GET /invitation/ 404",
        "the page is at /invitation/{token}",
        "GET /api/invitations/3 200",
        "naïve /srv/media/tv",
    ] {
        assert_eq!(without_invitations(kept, REDACTED), kept, "{kept}");
        assert_eq!(withheld(kept), kept, "{kept}");
    }
}
