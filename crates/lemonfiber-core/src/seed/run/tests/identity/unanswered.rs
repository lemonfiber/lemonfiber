//! What a first run whose adapter gave no answer leaves for the next one.

use super::*;
use crate::test_support::media;

/// How often the media server was asked to create its administrator.
fn asked(http: &Fake) -> usize {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(media::identity("create_admin")))
        .count()
}

/// How often two runs ask for the administrator where the first is answered with `first`,
/// and what the first left on record against the plugin.
async fn twice(tag: &str, first: Answer) -> (usize, Vec<crate::plugin::Nonconforming>) {
    let env = config_scratch(&format!("jellyfin-unanswered-{tag}"));
    if let Some(parent) = env.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let project = lemonfiber_fixtures::scratch::Scratch::new("identity-stack-unanswered");
    let key = crate::plugin::key_file(&project, media::ADAPTER);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&project));
    let http = Fake::by_path_in_turn(vec![
        (
            media::identity("startup_completed"),
            vec![media::answered(&false)],
        ),
        (media::identity("create_admin"), vec![first, media::taken()]),
    ]);
    let ctx = seed_ctx(true, Some(vec![0x11; 24]), Some(env.to_path_buf())).with_http(http.clone());
    let base = crate::baseline::Baseline::new();
    let mut kept = Vec::new();
    for run in 0..2 {
        let said = identity_at(&ctx, &[media_server_svc()], &[], &base, &project)
            .await
            .0;
        println!("SEEN {tag}, run {run}: {said:?}");
        if run == 0 {
            kept = crate::app::plugins::conformance::held(&ctx).unwrap_or_default();
        }
    }
    println!("SEEN {tag}: kept {kept:?}, asked {}", asked(&http));
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    (asked(&http), kept)
}

/// **A call no whole answer came to is asked again by the next run**, whether the adapter
/// was never reached, was cut off once it had taken the call, or was too late, and nothing
/// is kept against its plugin.
#[tokio::test]
async fn a_call_no_whole_answer_came_to_is_asked_again_by_the_next_run() {
    let mut wrong = Vec::new();
    for (tag, first) in [
        ("never-connected", Answer::unreached("connection refused")),
        ("cut-off", Answer::went_quiet("connection reset by peer")),
        ("too-late", Answer::went_quiet("operation timed out")),
    ] {
        let (asked, kept) = twice(tag, first).await;
        if asked != 2 || !kept.is_empty() {
            wrong.push((tag, asked, kept));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// An answer outside the contract stays on record, and keeps the next run from asking.
#[tokio::test]
async fn a_wrong_answer_stays_on_record_against_the_plugin() {
    let (asked, kept) = twice("wrong", Answer::reply(200, "not what was asked")).await;

    assert_eq!(asked, 1);
    assert_eq!(kept.len(), 1, "{kept:?}");
}
