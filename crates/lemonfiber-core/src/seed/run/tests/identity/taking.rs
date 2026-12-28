//! A password minted for the media server's first run, until the server is seen to take it.

use super::*;

/// A media server whose first run waits, answering each attempt to create its
/// administrator in turn, with a household on the way in only once it was created.
fn creating(created: Vec<Answer>) -> Arc<Fake> {
    use crate::test_support::media;
    Fake::by_path_in_turn(vec![
        (
            media::identity("startup_completed"),
            vec![media::answered(&false)],
        ),
        (media::identity("create_admin"), created),
    ])
}

/// The password a run asked the media server to create its administrator with.
fn asked_with(asked: &lemonfiber_fixtures::http::Fake) -> Vec<String> {
    asked
        .requests()
        .iter()
        .filter(|one| {
            one.url
                .ends_with(crate::test_support::media::identity("create_admin"))
        })
        .filter_map(|one| {
            let said: serde_json::Value = serde_json::from_str(one.body.as_deref()?).ok()?;
            Some(said.get("password")?.as_str()?.to_owned())
        })
        .collect()
}

/// **A password not seen taken never replaces the one in force.** A media server that says
/// its first run is not done, over a password already recorded, and then does not take the
/// new one leaves the recorded one recorded and in the adapter's hands, and the new one
/// kept beside it. The next run gives the server that same one, and only a server that
/// took it puts it in place.
#[tokio::test]
async fn a_password_the_media_server_was_not_seen_to_take_waits_beside_the_one_in_force() {
    use crate::test_support::media;
    let env = config_scratch("jellyfin-not-taken");
    if let Some(parent) = env.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let setting = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;
    let pending = crate::app::credentials::pending::pending(setting);
    crate::test_support::recorded_as(&env, setting, "in-force");
    let project = lemonfiber_fixtures::scratch::Scratch::new("identity-stack-not-taken");
    let upstream = crate::plugin::key_file(&project, media::ADAPTER)
        .with_file_name(lemonfiber_contract::adapter::UPSTREAM_FILE);
    let _ = std::fs::create_dir_all(upstream.parent().unwrap_or(&project));
    let _ = std::fs::write(&upstream, "as it was");
    let http = creating(vec![
        media::refused(lemonfiber_contract::wire::Kind::Unavailable),
        media::taken(),
    ]);
    let ctx = seed_ctx(true, Some(vec![0x11; 24]), Some(env.to_path_buf())).with_http(http.clone());
    let run = || async {
        let base = crate::baseline::Baseline::new();
        identity_at(&ctx, &[media_server_svc()], &[], &base, &project)
            .await
            .0
    };

    let first = run().await;

    assert!(
        first
            .iter()
            .all(|one| !matches!(one.state, crate::seed::State::Wired)),
        "{first:?}"
    );
    assert_eq!(recorded_secret(&ctx, setting).as_deref(), Some("in-force"));
    let minted = recorded_secret(&ctx, &pending);
    assert!(minted.is_some(), "the new one is kept");
    assert_eq!(
        std::fs::read_to_string(&upstream).ok().as_deref(),
        Some("as it was")
    );

    let second = run().await;

    assert!(
        second
            .iter()
            .any(|one| matches!(one.state, crate::seed::State::Wired)),
        "{second:?} after {:?}",
        http.requests()
    );
    assert_eq!(recorded_secret(&ctx, setting), minted);
    assert_eq!(recorded_secret(&ctx, &pending), None);
    let minted = minted.unwrap_or_default();
    assert_eq!(asked_with(&http), vec![minted.clone(), minted.clone()]);
    assert!(std::fs::read_to_string(&upstream).is_ok_and(|held| held.contains(&minted)));
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}
