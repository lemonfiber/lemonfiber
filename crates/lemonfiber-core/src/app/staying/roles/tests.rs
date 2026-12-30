use super::Roles;
use crate::app::staying::Staying;
use crate::ports::service::Member;
use crate::test_support::media;

/// Bob, who administers the media server or does not.
fn bob(administers: bool) -> Member {
    let mut bob = media::member("bob", "Bob", true);
    bob.access.administrator = administers;
    bob
}

/// What is said of Bob's role, and whether he is named as one to give it to again, where he
/// administers the server `now` or not and `after` he was switched off.
fn told(now: bool, after: Option<bool>) -> (Option<String>, bool) {
    let staying = Staying {
        now: Some(vec![bob(now)]),
        removed: Vec::new(),
    };
    let roles = Roles {
        after: after.map(|administers| vec![bob(administers)]),
    };
    let said = roles.said(&staying, &bob(true), "jellyfin");
    let named = roles.named(&staying, &bob(true)).access.administrator;
    (said.map(|one| one.because), named)
}

/// Somebody switched off is said to have lost the role only where the server says so, to be given
/// it again only where they have it now, and otherwise what to do before a new way in.
#[test]
fn a_role_is_said_to_be_lost_only_where_the_server_says_so() {
    assert_eq!(told(true, Some(false)), (None, true));

    let (said, named) = told(false, Some(false));
    assert!(said.is_some_and(|said| said.contains("itself can give it again")) && !named);

    for after in [Some(true), None] {
        let (said, named) = told(true, after);
        let said = said.unwrap_or_default();
        assert!(
            said.contains("own page before lemonfiber reissue Bob"),
            "{said}"
        );
        assert!(!named);
    }

    let staying = Staying::default();
    let roles = Roles { after: None };
    assert_eq!(roles.said(&staying, &bob(false), "jellyfin"), None);
}
