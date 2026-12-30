//! The keys filed for the request gate and the request service at a media server installed
//! beside Emby that the household does not watch on.

use super::*;
use lemonfiber_fixtures::support::Question;

use crate::baseline::Baseline;
use crate::doctor::keys_left::Leaves as _;
use crate::seed::run::left;
use crate::test_support::{
    a_contracted_media_server, first_party, CONTRACTED_PORT, MEDIA_ADAPTER, MEDIA_UPSTREAM,
};

/// How the engine holds the other media server.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Other {
    /// Running.
    Runs,
    /// Stopped.
    Stopped,
    /// In no way it can say.
    Unread,
}

/// The engine holding the other media server as `other`, beside the request service.
fn holding(other: Other) -> Reporting {
    let held = [MEDIA_UPSTREAM, MEDIA_ADAPTER];
    let engine = if other == Other::Stopped {
        Reporting::holding(&held, Lifecycle::Exited, Health::None)
    } else {
        Reporting::holding(&held, Lifecycle::Running, Health::Healthy).publishing(&[(
            MEDIA_ADAPTER,
            "127.0.0.1",
            CONTRACTED_PORT,
        )])
    };
    engine.alongside(REQUESTS.running())
}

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
/// where the household `moved` on this run and the engine holds the `other` server.
async fn seeded(
    name: &str,
    http: &Arc<Fake>,
    (moved, other, rehearsing): (bool, Other, bool),
) -> Vec<Wiring> {
    seeded_over(name, http, (moved, other, rehearsing), &mut Baseline::new()).await
}

/// As [`seeded`], over what `baseline` records.
async fn seeded_over(
    name: &str,
    http: &Arc<Fake>,
    (moved, other, rehearsing): (bool, Other, bool),
    baseline: &mut Baseline,
) -> Vec<Wiring> {
    let (at, env) = project(name);
    let (mut ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());
    ctx.dry_run = rehearsing;
    ctx.seams.engine = Arc::new(holding(other));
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
    if other == Other::Unread {
        ctx.seams.engine = Arc::new(holding(other).refusing(&[Question::List]));
    }
    left::seed_keys_left(&ctx, &fillers, &emby, requests.as_ref(), (moved, baseline)).await
}

/// The names `baseline` has lemonfiber's record of the switch name, asked as `doctor` asks it.
fn known(name: &str, baseline: &Baseline) -> Vec<String> {
    let (at, env) = project(name);
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), filing(&[]));
    crate::seed::run::save_baseline(&ctx, baseline);
    left::Known::of(&ctx)
        .left()
        .into_iter()
        .flat_map(|one| one.names)
        .collect()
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

        let wirings = seeded("emby-left", &http, (moved, Other::Runs, false)).await;

        assert_eq!(
            wirings.iter().map(|one| &one.state).collect::<Vec<_>>(),
            [&State::Wired],
            "{wirings:?}"
        );
        assert_eq!(revoked(&http), ["a-former-key", "a-former-key"]);
    }
    let none = filing(&[]);
    assert!(seeded("emby-left-none", &none, (true, Other::Runs, false))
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

    let wirings = seeded("emby-left-stopped", &http, (true, Other::Stopped, false)).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(State::LeftOff { reason })
                if reason.contains("lemonfiber-request-gate or Seerr") && reason.contains("API keys")
        ),
        "{wirings:?}"
    );
    assert!(
        seeded("emby-left-since", &http, (false, Other::Stopped, false))
            .await
            .is_empty()
    );
}

/// One that does not answer is one the next seed comes back to, where it runs and where the
/// engine cannot say whether it does.
#[tokio::test]
async fn a_server_that_does_not_answer_and_may_run_is_left_to_the_next_seed() {
    let http = Fake::by_path(vec![(
        requests::intake("minted_as"),
        requests::answered(&"Seerr"),
    )]);

    for (name, other) in [
        ("emby-left-silent", Other::Runs),
        ("emby-left-unread", Other::Unread),
    ] {
        let wirings = seeded(name, &http, (true, other, false)).await;

        assert!(
            matches!(
                wirings.first().map(|one| &one.state),
                Some(State::Skipped { .. })
            ),
            "{name}: {wirings:?}"
        );
    }
}

/// **Keys left at a server that could not be asked are known until they are gone**: recorded as
/// the household leaves it, through every seed that still cannot ask it, and no longer once a
/// seed revokes them, each under the name it was filed as when the household left.
#[tokio::test]
async fn keys_left_are_known_until_a_seed_revokes_them() {
    let mut baseline = Baseline::new();
    let http = filing(&["a-former-key"]);
    let names = ["lemonfiber-request-gate", "Seerr"];

    seeded_over(
        "emby-left-known",
        &http,
        (true, Other::Stopped, true),
        &mut baseline,
    )
    .await;
    assert!(known("emby-left-known-rehearsed", &baseline).is_empty());

    for moved in [true, false] {
        seeded_over(
            "emby-left-known",
            &http,
            (moved, Other::Stopped, false),
            &mut baseline,
        )
        .await;
        assert_eq!(known("emby-left-known-kept", &baseline), names, "{moved}");
    }

    seeded_over(
        "emby-left-known",
        &http,
        (false, Other::Runs, false),
        &mut baseline,
    )
    .await;
    assert_eq!(revoked(&http), ["a-former-key", "a-former-key"]);
    assert!(known("emby-left-known-gone", &baseline).is_empty());
}

/// Keys the server does not revoke stay known, and none filed there any more are not.
#[tokio::test]
async fn keys_a_server_keeps_stay_known_and_none_there_are_not() {
    let mut baseline = Baseline::new();
    let refusing = Fake::by_path(vec![
        (requests::intake("minted_as"), requests::answered(&"Seerr")),
        (media::serve("filed_as"), media::answered(&["a-former-key"])),
    ]);
    seeded_over(
        "emby-left-refused",
        &refusing,
        (false, Other::Runs, false),
        &mut baseline,
    )
    .await;
    assert!(!known("emby-left-refused-known", &baseline).is_empty());

    seeded_over(
        "emby-left-deleted",
        &filing(&[]),
        (false, Other::Runs, false),
        &mut baseline,
    )
    .await;
    assert!(known("emby-left-deleted-known", &baseline).is_empty());
}

/// **The start that brings such a server up again says what revokes its keys**, and one that
/// finds it running already, or does not bring it up, says nothing of it.
#[tokio::test]
async fn a_start_that_brings_the_server_up_again_says_what_revokes_its_keys() {
    use crate::app::engine::Containers;
    let mut baseline = Baseline::new();
    seeded_over(
        "emby-left-again",
        &filing(&["a-former-key"]),
        (true, Other::Stopped, false),
        &mut baseline,
    )
    .await;
    let (at, env) = project("emby-left-again-started");
    let (mut ctx, _) = emby_ctx((&at, env), holding_emby(), filing(&[]));
    let stopped = Containers::default();
    ctx.seams.engine = Arc::new(holding(Other::Runs));
    assert!(left::brought_up(&ctx, &stopped).await.is_empty());
    crate::seed::run::save_baseline(&ctx, &baseline);

    let said = left::brought_up(&ctx, &stopped).await;

    assert!(
        matches!(said.as_slice(), [Wiring { state: State::LeftOff { reason }, .. }]
            if reason.contains("lemonfiber-request-gate or Seerr")
                && reason.contains("lemonfiber seed")),
        "{said:?}"
    );
    let running = Containers::read(&ctx).await;
    assert!(left::brought_up(&ctx, &running).await.is_empty());
    ctx.seams.engine = Arc::new(holding(Other::Stopped));
    assert!(left::brought_up(&ctx, &stopped).await.is_empty());
}

/// A rehearsal says how many it would revoke and revokes none.
#[tokio::test]
async fn a_rehearsal_revokes_no_key_left_behind() {
    let http = filing(&["a-former-key"]);

    let wirings = seeded("emby-left-rehearsed", &http, (true, Other::Runs, true)).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(State::WouldWire { yours: Some(yours), .. }) if yours.starts_with("2 keys")
        ),
        "{wirings:?}"
    );
    assert!(revoked(&http).is_empty());
}
