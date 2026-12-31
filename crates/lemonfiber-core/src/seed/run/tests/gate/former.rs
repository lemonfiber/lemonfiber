//! A key of the gate's at a media server the household signed in through before.

use lemonfiber_manifest::Wiring as Link;

use super::*;
use crate::app::keeping_out::turn::turn;
use crate::app::targets::MediaServer;
use crate::app_keys::GATE_APP;
use crate::test_support::MEDIA_ADAPTER;
use crate::wiring::{Chosen, Fillers};

/// Two media servers among `chosen`, written at `project`, both set up by lemonfiber.
fn both(ctx: &Ctx, project: &std::path::Path, chosen: &str) -> Fillers {
    let installed: Vec<crate::plugin::Installed> = media::moved()
        .into_iter()
        .chain([crate::test_support::a_media_server_of(&["movies", "tv"])])
        .collect();
    let trusted: Vec<_> = crate::test_support::first_party("contracted")
        .iter()
        .chain(crate::plugin::first_party::EMBEDDED)
        .copied()
        .collect();
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|mut manifest| {
            manifest.services = Vec::new();
            manifest.wirings.retain(|one: &Link| one.to.is_none());
            Fillers::trusting(
                &manifest,
                &installed,
                &Chosen::read(Some(chosen)),
                Some(project),
                &trusted,
            )
        })
        .unwrap_or_default();
    for server in fillers
        .services()
        .filter_map(|one| MediaServer::at(&fillers, one))
    {
        if let Some(env) = ctx.settings.env_file.as_deref() {
            crate::test_support::recorded_as(env, &server.setting, "held");
        }
    }
    fillers
}

/// What a seed says of the gate's keys at the server used before, where the household signs
/// in through the other one now and `chosen` is its choice.
async fn former(ctx: &Ctx, project: &std::path::Path, chosen: &str) -> Vec<State> {
    let fillers = both(ctx, project, chosen);
    let now = MediaServer::of(&fillers);
    assert_eq!(
        now.as_ref().map(|one| one.filler.id.as_str()),
        Some(MEDIA_ADAPTER)
    );
    super::super::super::gate::seed_former_keys(ctx, &fillers, now.as_ref())
        .await
        .into_iter()
        .map(|one| one.state)
        .collect()
}

/// Watching from Jellyfin still, signing in through the other server.
const APART: &str = "identity.source=media-adapter,media.serve=jellyfin-adapter";

/// Both through the other server.
const MOVED: &str = "identity.source=media-adapter,media.serve=media-adapter";

#[tokio::test]
async fn a_key_at_the_server_used_before_is_revoked_there_and_remembered() {
    let http = serving(&["left"], "fresh", true, true);
    let (ctx, at, _) = gate_ctx("gate-former", true, &[], None, http.clone());

    assert_eq!(former(&ctx, &at, APART).await, vec![State::Wired]);

    assert_eq!(revoked(&http), vec!["left".to_owned()]);
    let hash = crate::ports::digest::sha256("left");
    assert_eq!(
        crate::app::keeping_out::made::kept(&ctx).hashes(),
        vec![hash]
    );
}

/// A server that does not list its keys may hold one: said with what to do where it is in
/// use, and settled where the choice stopped it, since nothing can use the key there.
#[tokio::test]
async fn a_key_that_may_be_left_at_a_server_not_answering_is_said_with_what_to_do() {
    let http = Fake::by_path(vec![(media::serve("filed_as"), media::unavailable())]);
    let (ctx, at, _) = gate_ctx("gate-former-silent", true, &[], None, http.clone());
    assert!(
        former(&ctx, &at, APART).await.is_empty(),
        "no key was made there"
    );

    let fillers = both(&ctx, &at, APART);
    let left = fillers
        .service(media::ADAPTER)
        .and_then(|one| MediaServer::at(&fillers, one));
    let Some(left) = left else {
        unreachable!("the moved media server is one keys are made at");
    };
    let remembered = crate::app::keeping_out::made::changed(&ctx, |record| {
        record.made(GATE_APP, left.id(), "hash");
    });
    assert!(remembered.is_ok());

    let silent = former(&ctx, &at, APART).await;
    assert!(
        matches!(silent.as_slice(), [State::Skipped { reason }]
            if reason.contains("lemonfiber seed") && reason.contains("opens")),
        "{silent:?}"
    );
    let stopped = former(&ctx, &at, MOVED).await;
    assert!(
        matches!(stopped.as_slice(), [State::Unmatched { reason }]
            if reason.contains("is stopped") && reason.contains("lemonfiber seed")),
        "{stopped:?}"
    );
}

/// Neither the gate's routes nor the keys left elsewhere are touched while another run
/// changes the media server's keys.
#[tokio::test(start_paused = true)]
async fn no_key_is_made_or_revoked_while_another_run_changes_them() {
    let http = serving(&["left"], "fresh", true, true);
    let (ctx, at, _) = gate_ctx("gate-turn", true, CURATORS, None, http.clone());
    let held = turn(&ctx).await;
    assert!(held.is_ok());

    let (state, _) = seeded(&ctx, &http, true, &at).await;
    assert!(
        matches!(&state, Some(State::Skipped { reason }) if reason.contains("another run")),
        "{state:?}"
    );
    let left = former(&ctx, &at, APART).await;
    assert!(
        matches!(left.as_slice(), [State::Skipped { .. }]),
        "{left:?}"
    );
    assert!(!minted_on(&http) && revoked(&http).is_empty());

    drop(held);
    let (state, _) = seeded(&ctx, &http, true, &at).await;
    assert_eq!(state, Some(State::Wired));
}
