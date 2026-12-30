//! The keys filed for the request gate and the request service at a media server installed
//! beside Emby that the household does not watch on.

use super::*;
use crate::test_support::{a_contracted_media_server, first_party, CONTRACTED_PORT, MEDIA_ADAPTER};

/// Emby and another media server beside it, with the request service.
fn both(project: &std::path::Path) -> crate::wiring::Fillers {
    let installed: Vec<_> = embied()
        .into_iter()
        .chain(REQUESTS.installed())
        .chain([
            emby_gate(),
            a_contracted_media_server(Some(lemonfiber_manifest::ApiKind::Jellyfin.name())),
        ])
        .collect();
    let trusted: Vec<_> = beside_the_bundle(&GATE_TRUSTED)
        .into_iter()
        .chain(first_party("contracted"))
        .collect();
    fillers_trusting(services(), &installed, project, &trusted)
}

/// What asking each media server beside Emby for the keys left there comes to over `http`,
/// where the household `moved` on this run and the other server `runs`.
async fn seeded(
    name: &str,
    http: &Arc<Fake>,
    (moved, runs, rehearsing): (bool, bool, bool),
) -> Vec<Wiring> {
    let (at, env) = project(name);
    let (mut ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());
    ctx.dry_run = rehearsing;
    let other =
        if runs {
            Reporting::holding(&[MEDIA_ADAPTER], Lifecycle::Running, Health::Healthy)
                .publishing(&[(MEDIA_ADAPTER, "127.0.0.1", CONTRACTED_PORT)])
        } else {
            Reporting::holding(&[], Lifecycle::Running, Health::Healthy)
        };
    ctx.seams.engine = Arc::new(other.alongside(REQUESTS.running()));
    ctx.seams.confined = media::holding_keys(Arc::clone(&ctx.seams.confined), &[MEDIA_ADAPTER]);
    let fillers = both(&at);
    let emby = fillers
        .services()
        .filter_map(|filler| crate::app::targets::MediaServer::at(&fillers, filler))
        .find(|one| one.id() == SERVER);
    let asked = fillers
        .services()
        .find(|filler| filler.contracted("request.intake", 1));
    let (Some(emby), Some(asked)) = (emby, asked) else {
        unreachable!("the stack holds Emby and a request service");
    };
    let Some(requests) = crate::app::targets::requests_as_owner(&ctx, asked).await else {
        unreachable!("the request service is asked over its contract");
    };
    super::super::super::left::seed_keys_left(&ctx, &fillers, &emby, requests.as_ref(), moved).await
}

/// The other media server filing `keys` under each name it is asked for.
fn filing(keys: &[&str]) -> Arc<Fake> {
    Fake::by_path(vec![
        (requests::intake("minted_as"), requests::answered(&"Seerr")),
        (media::serve("filed_as"), media::answered(&keys)),
        (media::serve("revoke"), media::taken()),
    ])
}

/// The keys `http` was told to revoke.
fn revoked(http: &Fake) -> Vec<String> {
    media::served(&http.requests(), "revoke")
        .iter()
        .filter_map(|asked| asked.get("key")?.as_str().map(str::to_owned))
        .collect()
}

/// **Every key filed for the gate or the request service there is revoked**, whether or not
/// the household left on this run, and one that files none is not spoken of.
#[tokio::test]
async fn every_key_left_at_a_server_the_household_does_not_watch_on_is_revoked() {
    for moved in [true, false] {
        let http = filing(&["a-former-key"]);

        let wirings = seeded("emby-left", &http, (moved, true, false)).await;

        assert_eq!(
            wirings.iter().map(|one| &one.state).collect::<Vec<_>>(),
            [&State::Wired],
            "{wirings:?}"
        );
        assert_eq!(revoked(&http), ["a-former-key", "a-former-key"]);
    }
    let none = filing(&[]);
    assert!(seeded("emby-left-none", &none, (true, true, false))
        .await
        .is_empty());
    assert!(revoked(&none).is_empty());
}

/// **A server that is stopped is named as the household leaves it**, with the names its keys
/// are filed under and where they are deleted, as nothing a seed is to come back to, and is not
/// spoken of on every seed after.
#[tokio::test]
async fn a_server_that_cannot_be_asked_is_named_as_the_household_leaves_it() {
    let http = filing(&["a-former-key"]);

    let wirings = seeded("emby-left-stopped", &http, (true, false, false)).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(State::LeftOff { reason })
                if reason.contains("lemonfiber-request-gate or Seerr") && reason.contains("API keys")
        ),
        "{wirings:?}"
    );
    assert!(seeded("emby-left-since", &http, (false, false, false))
        .await
        .is_empty());
}

/// One that runs and does not answer is one the next seed comes back to.
#[tokio::test]
async fn a_server_that_runs_and_does_not_answer_is_left_to_the_next_seed() {
    let http = Fake::by_path(vec![(
        requests::intake("minted_as"),
        requests::answered(&"Seerr"),
    )]);

    let wirings = seeded("emby-left-silent", &http, (true, true, false)).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(State::Skipped { .. })
        ),
        "{wirings:?}"
    );
}

/// A rehearsal says how many it would revoke and revokes none.
#[tokio::test]
async fn a_rehearsal_revokes_no_key_left_behind() {
    let http = filing(&["a-former-key"]);

    let wirings = seeded("emby-left-rehearsed", &http, (true, true, true)).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(State::WouldWire { yours: Some(yours), .. }) if yours.starts_with("2 keys")
        ),
        "{wirings:?}"
    );
    assert!(revoked(&http).is_empty());
}
