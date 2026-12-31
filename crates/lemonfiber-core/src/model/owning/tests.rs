//! What is said of a service lemonfiber does not hold.

use super::{Ownerless, Unowned};

#[test]
fn each_way_it_stands_is_said_by_name_and_with_what_to_do() {
    for (standing, says, does, command) in [
        (
            Ownerless::Closed,
            "Nobody in the household can reach Seerr yet",
            "opens it once lemonfiber holds it",
            Some("lemonfiber seed"),
        ),
        (
            Ownerless::Elsewhere,
            "Somebody else holds Seerr",
            "comes to hold it again",
            Some("lemonfiber seed"),
        ),
        (
            Ownerless::SignedOut,
            "does not sign in to Seerr any more",
            "comes to hold it again",
            Some("lemonfiber seed"),
        ),
        (
            Ownerless::Lost,
            "Nobody owns Seerr now",
            "keeps it closed to the household",
            Some("lemonfiber seed"),
        ),
        (
            Ownerless::Reachable,
            "The household may still reach Seerr",
            "closes it to the household",
            Some("lemonfiber up"),
        ),
        (
            Ownerless::Refused,
            "Seerr does not take the key",
            "do what it says",
            Some("lemonfiber seed"),
        ),
        (
            Ownerless::Silent,
            "Seerr does not say who owns it",
            "whether it runs",
            Some("lemonfiber status"),
        ),
        (
            Ownerless::Nobodys,
            "Nobody owns Seerr yet. Whoever signs in first becomes its owner",
            "now",
            None,
        ),
        (
            Ownerless::Unguarded,
            "does not guard who becomes the owner of Seerr",
            "is you",
            None,
        ),
    ] {
        let one = Unowned::of("seerr", "Seerr", standing);

        assert_eq!(
            (one.service.as_str(), one.name.as_str()),
            ("seerr", "Seerr")
        );
        assert!(one.why.contains(says), "{one:?}");
        assert!(one.remedy.action.contains(does), "{one:?}");
        assert_eq!(one.remedy.detail.as_deref(), command, "{standing:?}");
    }
}
