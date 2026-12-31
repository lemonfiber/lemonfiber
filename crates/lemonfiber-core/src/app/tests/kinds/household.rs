//! What the household answers with, each written under its own kind.

use super::*;

#[tokio::test]
async fn a_dispatched_household_serialises_under_its_own_kind() {
    // Nothing is recorded to sign in with, so the view reports itself unavailable —
    // which still exercises the dispatch, envelope and serialise arms for its outcome.
    let json = dispatch(Command::Household { member: None }, &ctx(Ok(spoke(""))))
        .await
        .ok()
        .map(|outcome| outcome.envelope().to_json().unwrap_or_default())
        .unwrap_or_default();
    assert!(
        json.contains("\"kind\":\"household\""),
        "envelope names the kind"
    );
}

/// The shelf reports itself unread rather than empty where there is nothing to sign
/// in to the media server with — which is the distinction the whole report is built
/// around, and the one that would tell a household they own nothing on the day the
/// server rebooted.
#[tokio::test]
async fn a_shelf_with_no_media_server_behind_it_is_unread_not_empty() {
    let json = dispatch(
        Command::Held(crate::app::Shelf {
            member: crate::app::Whom::Named("ada".to_owned()),
            most: 25,
        }),
        &ctx(Ok(spoke(""))),
    )
    .await
    .ok()
    .map(|outcome| outcome.envelope().to_json().unwrap_or_default())
    .unwrap_or_default();
    assert!(
        json.contains("\"kind\":\"held\""),
        "envelope names the kind"
    );
    assert!(
        json.contains("\"available\":false"),
        "an unread shelf reported itself as read: {json}"
    );
    assert!(
        json.contains("cannot be asked over its contracts"),
        "an unread shelf did not say why: {json}"
    );
}

/// Both writes about what a household may ask for answer with the household.
///
/// Nothing is recorded to sign in with, so each refuses rather than writing — which
/// is the answer worth having here: the refusal names what was *not* changed, and a
/// command that reported a limit it had failed to set would be the worse of the two
/// ways to be wrong.
#[tokio::test]
async fn choosing_and_deciding_refuse_rather_than_claim_a_change() {
    let context = ctx(Ok(spoke("")));
    let chosen = dispatch(
        Command::Allowing(Chosen {
            member: None,
            policy: Some(crate::asking::Policy::Trusted),
            quota: None,
        }),
        &context,
    )
    .await;
    let decided = dispatch(
        Command::Deciding(Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::TurnedDown {
                reason: "no room this month".to_owned(),
            },
        }),
        &context,
    )
    .await;

    for refused in [chosen, decided] {
        let code = refused.err().map(|problem| problem.code);
        assert_eq!(
            code,
            Some(crate::error::codes::quota::UNREACHABLE),
            "{code:?}"
        );
    }
}

/// A refusal with no reason is refused before anything is reached.
///
/// It never gets as far as the service, which is the point: a blank reason is the
/// silent decline this exists to prevent, and it is stopped where it is written
/// rather than after somebody's request has already been turned down.
#[tokio::test]
async fn a_decline_with_a_blank_reason_never_reaches_the_service() {
    let refused = dispatch(
        Command::Deciding(Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::TurnedDown {
                reason: "   ".to_owned(),
            },
        }),
        &ctx(Ok(spoke(""))),
    )
    .await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::quota::NO_REASON)
    );
}
