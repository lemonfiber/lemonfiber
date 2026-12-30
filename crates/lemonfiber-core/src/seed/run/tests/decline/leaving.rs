//! The media server a household moved away from holds no key of the decline service's any more.

use super::*;
use crate::test_support::{first_party, MEDIA_ADAPTER};

/// What a seed says and revokes in a household that moved to another plugin's media server,
/// which files the service's own key: the server it left is administered where `reached`, files
/// `filed` under the service's name and answers a revocation with `revoking`.
async fn moved_away(
    name: &str,
    reached: bool,
    filed: &[&str],
    revoking: Answer,
) -> (Option<State>, Vec<String>) {
    let left = |operation| media::MOVED.at("media.serve", 1, operation);
    let http = Fake::by_path(vec![
        (left("filed_as"), media::answered(&filed)),
        (left("revoke"), revoking),
        (media::serve("filed_as"), media::answered(&["kept"])),
    ]);
    let (mut ctx, at, _) = decline_ctx(name, reached, Some("kept"), http.clone());
    ctx.seams.engine = Arc::new(
        crate::test_support::contracted_engine(&[MEDIA_ADAPTER])
            .over(Arc::clone(&ctx.seams.engine)),
    );
    ctx.seams.confined = crate::test_support::adapted::holding_keys(
        Arc::clone(&ctx.seams.confined),
        &[MEDIA_ADAPTER],
    );
    let installed: Vec<_> = media::moved()
        .into_iter()
        .chain(REQUESTS.installed())
        .chain([
            crate::test_support::a_contracted_media_server(None),
            a_contracted_decline(),
        ])
        .collect();
    let trusted: Vec<_> = DECLINE_TRUSTED
        .into_iter()
        .chain(first_party("contracted"))
        .collect();
    let fillers = crate::test_support::stack_fillers_choosing(
        stack(true),
        &installed,
        (Some(&at), &super::super::beside_the_bundle(&trusted)),
        &crate::wiring::Chosen::read(Some(&format!("identity.source={MEDIA_ADAPTER}"))),
    );
    seeded_over(&ctx, &http, true, &fillers).await
}

/// Its key is taken off the server the household left, and the one it holds stays.
#[tokio::test]
async fn the_key_is_taken_off_the_server_the_household_left() {
    let (state, revoked) = moved_away("decline-left", true, &["before"], media::taken()).await;

    assert_eq!(state, Some(State::AlreadyWired));
    assert_eq!(revoked, ["before"]);
}

/// A server that will not give the key up is said, not called done.
#[tokio::test]
async fn a_server_that_keeps_the_key_is_said() {
    let (state, _) = moved_away("decline-left-kept", true, &["before"], media::refusing()).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
}

/// A server with nothing filed, and one lemonfiber does not administer, have nothing to give up.
#[tokio::test]
async fn a_server_with_no_key_or_no_administrator_has_nothing_to_give_up() {
    for (name, reached, filed) in [
        ("decline-left-none", true, &[][..]),
        ("decline-left-unreached", false, &["before"][..]),
    ] {
        let (state, revoked) = moved_away(name, reached, filed, media::taken()).await;

        assert_eq!(state, Some(State::AlreadyWired), "{name}");
        assert!(revoked.is_empty(), "{name}: {revoked:?}");
    }
}
