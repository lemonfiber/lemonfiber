use super::{Consent, Review, Stance, Yes};
use crate::config::{
    store::REDACTED, DATA_ROOT_KEY, FRONT_DOOR_KEY, PROVIDER_HOST_KEY, PROVIDER_PASS_KEY,
    PROVIDER_USER_KEY,
};
use crate::reconfigure::Cost;

/// A change typed as a command, its cost not agreed to, that is not a rehearsal.
const TYPED: Consent = Consent {
    yes: Yes::Typed,
    rehearsing: false,
};

/// The same, agreed to.
const AGREED: Consent = Consent {
    yes: Yes::Agreed,
    rehearsing: false,
};

#[test]
fn a_consequential_change_nobody_agreed_to_is_staged_and_writes_nothing() {
    let review = Review::proposed(DATA_ROOT_KEY, Some("/srv/old"), "/srv/new", &TYPED);
    assert_eq!(review.stance, Stance::Pending);
    assert!(!review.writes());
    assert!(review.differs());
    assert_eq!(review.change.cost, Cost::Consequential);
    assert_eq!(review.change.from.as_deref(), Some("/srv/old"));
    assert_eq!(review.change.to, "/srv/new");
}

#[test]
fn the_same_change_agreed_to_reaches_the_file() {
    let review = Review::proposed(DATA_ROOT_KEY, Some("/srv/old"), "/srv/new", &AGREED);
    assert_eq!(review.stance, Stance::Applied);
    assert!(review.writes());
}

/// Every setting lemonfiber or the stack reads, so one that is added is held to this too.
#[test]
fn a_change_nobody_said_yes_to_is_staged_whichever_setting_it_is() {
    let unsaid = Consent {
        yes: Yes::Unsaid,
        rehearsing: false,
    };
    let every: Vec<&str> = crate::config::SETTINGS
        .iter()
        .copied()
        .chain(crate::settings::read_by_the_stack())
        .collect();
    assert!(every.iter().any(|key| Yes::Typed.covers(key)));
    assert!(every.iter().any(|key| !Yes::Typed.covers(key)));
    for key in every {
        let review = Review::proposed(key, Some("held"), "asked for", &unsaid);
        assert_eq!(review.stance, Stance::Pending, "{key}");
        assert!(!review.writes(), "{key}");
    }
}

#[test]
fn a_cheap_change_needs_nobody_to_agree_to_it() {
    let review = Review::proposed(FRONT_DOOR_KEY, None, "jellyfin", &TYPED);
    assert_eq!(review.stance, Stance::Applied);
    assert_eq!(review.change.cost, Cost::Cheap);
    assert_eq!(review.change.from, None);
}

#[test]
fn a_rehearsal_stages_even_a_cheap_change() {
    let rehearsing = Consent {
        yes: Yes::Agreed,
        rehearsing: true,
    };
    let review = Review::proposed(FRONT_DOOR_KEY, None, "jellyfin", &rehearsing);
    assert_eq!(review.stance, Stance::Pending);
    assert!(!review.writes());
}

#[test]
fn a_setting_that_already_holds_what_was_asked_for_has_nothing_to_do() {
    let review = Review::proposed(DATA_ROOT_KEY, Some("/srv/media"), "/srv/media", &TYPED);
    assert_eq!(review.stance, Stance::Unchanged);
    assert!(!review.writes());
    assert!(!review.differs());
}

/// Two different passwords are two different values, and the comparison is made
/// on what was given rather than on what is shown — a diff read after the
/// withholding would call every password change a no-op.
#[test]
fn a_replaced_credential_is_withheld_on_both_sides_and_still_reads_as_a_change() {
    let review = Review::proposed(PROVIDER_PASS_KEY, Some("old-pass"), "new-pass", &TYPED);
    assert_eq!(review.stance, Stance::Applied);
    assert_eq!(review.change.from.as_deref(), Some(REDACTED));
    assert_eq!(review.change.to, REDACTED);
}

/// A setting emptied is emptied rather than withheld: there is nothing there to
/// keep back, and a blank shown as a redaction reads as a value still in force.
#[test]
fn a_credential_cleared_is_shown_as_empty_rather_than_as_something_withheld() {
    let review = Review::proposed(PROVIDER_PASS_KEY, Some("old-pass"), "", &TYPED);
    assert_eq!(review.change.to, "");
}

/// A setting somebody vouched for is shown as it is, and one nobody has is
/// withheld whether or not its name sounds like a credential — a Usenet provider
/// issues account numbers as usernames, and half a paid login is a credential.
#[test]
fn what_is_shown_is_what_the_settings_listing_shows() {
    let host = Review::proposed(PROVIDER_HOST_KEY, None, "news.example.net", &TYPED);
    assert_eq!(host.change.to, "news.example.net");

    let user = Review::proposed(PROVIDER_USER_KEY, None, "someone", &TYPED);
    assert_eq!(user.change.to, REDACTED);
}

#[test]
fn a_proposal_turned_away_writes_nothing_and_carries_the_reason() {
    let review = Review::proposed(FRONT_DOOR_KEY, None, "jellyfin", &TYPED)
        .blocked("the service refused it");
    assert_eq!(review.stance, Stance::Blocked);
    assert!(!review.writes());
    assert!(!review.differs());
    assert_eq!(review.refusal, Some("the service refused it".into()));
}

#[test]
fn a_proposal_carries_what_proving_the_replacement_came_to() {
    let proof = crate::validate::Validation::Valid {
        observed: "answered a search".to_owned(),
    };
    let review = Review::proposed(FRONT_DOOR_KEY, None, "jellyfin", &TYPED).proven(proof);
    assert!(review
        .proof
        .is_some_and(|came| matches!(came, crate::validate::Validation::Valid { .. })));
}
