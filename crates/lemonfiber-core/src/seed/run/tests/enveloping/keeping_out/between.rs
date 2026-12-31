//! The keys of a household that watches from one media server, signs in through another and
//! has its invitations declined at either.

use lemonfiber_manifest::Wiring as Link;

use super::*;
use crate::ports::digest::sha256;
use crate::ports::service::Guarded;
use crate::test_support::MEDIA_ADAPTER;
use crate::wiring::{Chosen, Fillers};

/// Watching from Jellyfin and signing in through the other server.
const APART: &str = "identity.source=media-adapter,media.serve=jellyfin-adapter";

/// Both through the other server.
const MOVED: &str = "identity.source=media-adapter,media.serve=media-adapter";

/// Two media servers and a guard among `chosen`, the decline service linked to Jellyfin by
/// name where `linked`, written at `project`: the other server serves what Jellyfin does, and so
/// takes its place, only where it was chosen for both.
fn between(project: &std::path::Path, chosen: &str, linked: bool) -> Fillers {
    let other = if chosen == MOVED {
        crate::test_support::a_media_server_of(&["movies", "tv"])
    } else {
        crate::test_support::a_contracted_media_server(None)
    };
    let installed: Vec<crate::plugin::Installed> = media::moved()
        .into_iter()
        .chain([other, crate::test_support::a_stream_guard(1)])
        .collect();
    let link = Link {
        by: crate::app::invite::declining::SERVICE.to_owned(),
        asks: None,
        each: false,
        filled_by: None,
        to: Some(media::PLUGIN.to_owned()),
        why: Some("It declines there".to_owned()),
    };
    let trusted: Vec<_> = crate::test_support::first_party("contracted")
        .iter()
        .chain(crate::plugin::first_party::EMBEDDED)
        .copied()
        .collect();
    crate::test_support::stack()
        .manifest()
        .map(|mut manifest| {
            manifest.services = Vec::new();
            manifest.wirings.retain(|one| one.to.is_none());
            manifest.wirings.extend(linked.then_some(link));
            Fillers::trusting(
                &manifest,
                &installed,
                &Chosen::read(Some(chosen)),
                Some(project),
                &trusted,
            )
        })
        .unwrap_or_default()
}

/// The SHA-256 of each of `keys`, as an envelope names them.
fn named(keys: &[&str]) -> Vec<String> {
    let mut named: Vec<String> = keys.iter().map(|key| sha256(key)).collect();
    named.sort_unstable();
    named
}

/// A server listing `key` for the first of the services a key is made for, and none for the
/// second.
fn lists(key: &str) -> Vec<Answer> {
    vec![
        media::answered(&[key]),
        media::answered(&Vec::<String>::new()),
    ]
}

/// What a guard enforcing the key `before`, which answers `enforcing` where it is asked, is
/// handed as the servers list keys as `filed` in turn, and how that came out.
async fn told(
    name: &str,
    (chosen, linked): (&str, bool),
    filed: Vec<Answer>,
    enforcing: Option<&Guarded>,
) -> (Vec<Vec<String>>, Option<State>) {
    let held = enforcing.map_or_else(
        || vec![media::unavailable()],
        |held| {
            let after = Guarded {
                kept_out: named(&["one", "two", "before"]),
                ..held.clone()
            };
            vec![media::answered(held), media::answered(&after)]
        },
    );
    let http = Fake::by_path_in_turn(vec![
        (media::serve("declared"), vec![media::answered(&fielded())]),
        (filed_as(), filed),
        (guarding(), held),
        (guard(), vec![Answer::reply(204, "")]),
    ]);
    let (mut ctx, project) = machine(name, Arc::clone(&http), false);
    ctx.seams.engine = Arc::new(
        crate::test_support::contracted_engine(&[GUARD, MEDIA_ADAPTER]).alongside(media::running()),
    );
    let key = crate::plugin::key_file(&project, MEDIA_ADAPTER);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&key));
    let _ = std::fs::write(&key, crate::test_support::CONTRACTED_KEY);
    let fillers = between(&project, chosen, linked);
    for server in fillers
        .services()
        .filter_map(|one| crate::app::targets::MediaServer::at(&fillers, one))
    {
        if let Some(env) = ctx.settings.env_file.as_deref() {
            crate::test_support::recorded_as(env, &server.setting, "held");
        }
    }

    let wirings = seed_envelope(
        &ctx,
        &fillers,
        Some(&project),
        &std::collections::BTreeSet::new(),
    )
    .await;

    let handed = envelopes(&http)
        .into_iter()
        .filter_map(|sent| serde_json::from_value::<Guarded>(sent).ok())
        .map(|sent| sent.kept_out)
        .collect();
    (handed, state(&wirings, ENVELOPE).cloned())
}

/// An envelope a guard enforces that keeps the key `before` out, naming another server than
/// the one watched from now.
async fn holding(name: &str) -> Guarded {
    Guarded {
        upstream: "http://the-one-before:8096".to_owned(),
        kept_out: named(&["before"]),
        ..first(name, 1).await
    }
}

#[tokio::test]
async fn the_keys_of_the_server_watched_from_and_of_the_one_signed_in_through_are_both_named() {
    let held = holding("between-first").await;

    let filed = [lists("one"), lists("two")].concat();
    let (handed, state) = told("between-both", (APART, false), filed, Some(&held)).await;
    assert_eq!(handed, vec![named(&["one", "two", "before"])]);
    assert_eq!(state, Some(State::Wired));

    let filed = [lists("one"), vec![media::unavailable()]].concat();
    let (handed, state) = told("between-one", (APART, false), filed, Some(&held)).await;
    assert_eq!(handed, vec![named(&["one", "before"])]);
    assert!(
        matches!(&state, Some(State::Skipped { reason }) if reason.contains("is not known")),
        "{state:?}"
    );
}

/// The household moved to another server, which stopped the one it left: a key once made there
/// stays kept out whether that one lists it or not, and it is not waited for, though the
/// decline service is linked to it by name.
#[tokio::test]
async fn a_key_stays_kept_out_for_good_and_a_server_left_is_not_waited_for() {
    let held = holding("between-left-first").await;
    for (name, linked) in [("between-declined", true), ("between-passed-over", false)] {
        let unlisted = [lists("two"), vec![media::unavailable()]].concat();
        let (handed, state) = told(name, (MOVED, linked), unlisted, Some(&held)).await;
        assert_eq!(handed, vec![named(&["two", "before"])], "{name}");
        assert_eq!(state, Some(State::Wired), "{name}");

        let gone = [lists("two"), lists("one")].concat();
        let name = format!("{name}-listed");
        let (handed, state) = told(&name, (MOVED, linked), gone, Some(&held)).await;
        assert_eq!(handed, vec![named(&["one", "two", "before"])], "{name}");
        assert_eq!(state, Some(State::Wired), "{name}");
    }
}

#[tokio::test]
async fn a_guard_that_does_not_say_what_it_enforces_is_handed_no_envelope() {
    let filed = [lists("one"), lists("two")].concat();
    let (handed, state) = told("between-unread", (APART, false), filed, None).await;
    assert!(handed.is_empty(), "{handed:?}");
    assert!(matches!(state, Some(State::Skipped { .. })), "{state:?}");
}
