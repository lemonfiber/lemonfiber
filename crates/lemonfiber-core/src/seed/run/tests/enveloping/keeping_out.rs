//! The keys the core makes at the media server, named to a stream guard that keeps them out
//! and to none that does not.

use super::*;
use crate::app::keeping_out::{filed, kept_out, turn::turn, New};
use crate::app::targets::MediaServer;
use crate::app_keys::DECLINE_APP;

/// The moved media server, as a key is made at it.
fn server(project: &std::path::Path) -> MediaServer {
    let fillers = at_minor(project, 1);
    let at = fillers
        .service(media::ADAPTER)
        .and_then(|one| MediaServer::at(&fillers, one));
    let Some(server) = at else {
        unreachable!("the moved media server is one keys are made at");
    };
    server
}

/// The administrator of the moved media server recorded, as a server lemonfiber set up has it.
fn administered(ctx: &Ctx, project: &std::path::Path) {
    if let Some(env) = ctx.settings.env_file.as_deref() {
        crate::test_support::recorded_as(env, &server(project).setting, "held");
    }
}

/// What handing out `key`, just made for the decline service, came to with the guards of
/// `fillers`.
async fn made(
    ctx: &Ctx,
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
    key: &str,
) -> Result<Vec<String>, String> {
    let new = New {
        app: DECLINE_APP,
        server: &server(project),
        key,
    };
    let turn = turn(ctx).await?;
    Box::pin(kept_out(ctx, fillers, &new, &turn)).await
}

/// Where the media server is asked for every key filed under a name.
fn filed_as() -> &'static str {
    media::serve("filed_as")
}

/// The media server's plugin and the guard's, written at `project`, the guard speaking
/// `stream.guard` at `minor`.
fn at_minor(project: &std::path::Path, minor: u32) -> crate::wiring::Fillers {
    let installed: Vec<crate::plugin::Installed> = media::moved()
        .into_iter()
        .chain(std::iter::once(crate::test_support::a_stream_guard(minor)))
        .collect();
    crate::test_support::stack_fillers(Vec::new(), &installed, Some(project), &[])
}

/// A declaration naming a token field, as a media server that reads one answers it.
fn fielded() -> crate::ports::service::Declared {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    declared.token.fields = vec![crate::ports::service::TokenField {
        header: "X-Emby-Authorization".to_owned(),
        schemes: vec!["MediaBrowser".to_owned()],
        field: "Token".to_owned(),
    }];
    declared.token.known_at = Some("/session".to_owned());
    declared
}

/// A media server declaring a token field and listing `key` under each name, or not
/// answering what it lists, and a guard enforcing `held` in turn and taking what it is
/// handed.
fn listing(key: Option<&str>, held: &[Answer]) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (media::serve("declared"), vec![media::answered(&fielded())]),
        (
            filed_as(),
            vec![key.map_or_else(media::unavailable, |key| media::answered(&[key]))],
        ),
        (guarding(), held.to_vec()),
        (guard(), vec![Answer::reply(204, "")]),
    ])
}

/// What a guard at `minor` is handed over `http`, and how that came out.
async fn handed(
    name: &str,
    http: &Arc<Fake>,
    minor: u32,
) -> (Vec<crate::ports::service::Guarded>, Option<State>) {
    let (ctx, project) = machine(name, Arc::clone(http), false);
    administered(&ctx, &project);
    let wirings = seed_envelope(
        &ctx,
        &at_minor(&project, minor),
        Some(&project),
        &std::collections::BTreeSet::new(),
    )
    .await;
    let sent = envelopes(http)
        .into_iter()
        .filter_map(|sent| serde_json::from_value(sent).ok())
        .collect();
    (sent, state(&wirings, ENVELOPE).cloned())
}

/// The one envelope a guard at `minor` holding none is handed.
async fn first(name: &str, minor: u32) -> crate::ports::service::Guarded {
    let http = listing(Some("one"), &[Answer::reply(200, "null")]);
    let (sent, _) = handed(name, &http, minor).await;
    let [envelope] = sent.as_slice() else {
        unreachable!("one envelope was not handed: {sent:?}");
    };
    envelope.clone()
}

#[tokio::test]
async fn a_guard_at_minor_0_is_handed_nothing_of_minor_1() {
    let envelope = first("envelope-minor-0", 0).await;
    assert!(envelope.kept_out.is_empty());
    assert!(envelope.declared.token.fields.is_empty());
    assert_eq!(envelope.declared.token.known_at, None);
}

#[tokio::test]
async fn a_guard_coming_to_minor_1_is_handed_every_key_at_the_next_seed_though_none_changed() {
    let before = first("envelope-minor-before", 0).await;
    let wanted = crate::ports::service::Guarded {
        declared: fielded(),
        kept_out: vec![crate::ports::digest::sha256("one")],
        ..before.clone()
    };
    let http = listing(
        Some("one"),
        &[media::answered(&before), media::answered(&wanted)],
    );

    let (sent, state) = handed("envelope-minor-after", &http, 1).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(sent, vec![wanted.clone()]);
    assert!(!http
        .requests()
        .iter()
        .any(|asked| asked.url.ends_with(media::serve("mint"))));

    let again = listing(Some("one"), &[media::answered(&wanted)]);
    let (sent, state) = handed("envelope-minor-again", &again, 1).await;
    assert_eq!(state, Some(State::AlreadyWired));
    assert!(sent.is_empty());

    let back = listing(
        Some("one"),
        &[media::answered(&wanted), media::answered(&before)],
    );
    let (sent, state) = handed("envelope-minor-back", &back, 0).await;
    assert_eq!(state, Some(State::Wired));
    assert_eq!(sent, vec![before]);
}

#[tokio::test]
async fn a_key_the_guard_leaves_out_fails_the_envelope_saying_so() {
    let wanted = first("envelope-left-out-first", 1).await;
    let without = crate::ports::service::Guarded {
        kept_out: Vec::new(),
        ..wanted
    };
    let http = listing(Some("one"), &[media::answered(&without)]);
    let (_, state) = handed("envelope-left-out", &http, 1).await;
    assert!(
        matches!(&state, Some(State::Failed { detail }) if detail.contains("does not refuse 1")),
        "{state:?}"
    );

    let unread = listing(
        Some("one"),
        &[media::answered(&without), media::unavailable()],
    );
    let (sent, state) = handed("envelope-unread-back", &unread, 1).await;
    assert_eq!(sent.len(), 1);
    assert!(
        !matches!(state, Some(State::Wired | State::AlreadyWired) | None),
        "{state:?}"
    );
}

#[tokio::test]
async fn keys_that_cannot_be_read_leave_the_guard_those_it_refuses() {
    let held = first("envelope-unlisted-first", 1).await;
    assert_eq!(held.kept_out.len(), 1);
    let http = listing(None, &[media::answered(&held)]);
    let (sent, state) = handed("envelope-unlisted", &http, 1).await;
    assert!(
        matches!(&state, Some(State::Skipped { reason }) if reason.contains("is not known")),
        "{state:?}"
    );
    assert!(sent.is_empty());
}

/// `held` with the key `two` kept out as well.
fn beside_two(held: &crate::ports::service::Guarded) -> crate::ports::service::Guarded {
    let mut after = held.clone();
    after.kept_out.push(crate::ports::digest::sha256("two"));
    after.kept_out.sort_unstable();
    after
}

#[tokio::test]
async fn a_new_key_is_named_to_the_guard_of_the_fillers_given_and_to_one_at_minor_0_never() {
    let held = first("key-named-first", 1).await;
    let http = listing(
        Some("one"),
        &[media::answered(&held), media::answered(&beside_two(&held))],
    );
    let (ctx, project) = machine("key-named", Arc::clone(&http), false);

    let unguarded = crate::test_support::stack_fillers(Vec::new(), &[], Some(&project), &[]);
    for fillers in [unguarded, at_minor(&project, 0)] {
        let told = made(&ctx, &project, &fillers, "two").await;
        assert_eq!(told, Ok(Vec::new()));
    }
    assert!(http.requests().is_empty());

    let told = made(&ctx, &project, &at_minor(&project, 1), "two").await;
    assert_eq!(told, Ok(Vec::new()));
    let mut keys = vec![
        crate::ports::digest::sha256("one"),
        crate::ports::digest::sha256("two"),
    ];
    keys.sort_unstable();
    let named: Vec<serde_json::Value> = envelopes(&http)
        .iter()
        .filter_map(|sent| sent.get("kept_out").cloned())
        .collect();
    assert_eq!(named, vec![serde_json::json!(keys)]);

    let _ = std::fs::remove_file(crate::plugin::key_file(&project, GUARD));
    let untold = made(&ctx, &project, &at_minor(&project, 1), "three").await;
    assert!(
        untold.is_err_and(|why| why.contains("does not answer")),
        "a guard not answering stops the change"
    );
}

/// Two guards at `minor`, and none chosen, beside the media server.
fn two(project: &std::path::Path, minor: u32) -> crate::wiring::Fillers {
    let installed: Vec<crate::plugin::Installed> = media::moved()
        .into_iter()
        .chain([
            crate::test_support::a_stream_guard(minor),
            crate::test_support::contracted(
                "another",
                "another-guard",
                lemonfiber_contract::capabilities::stream::guard::CAPABILITY,
            ),
        ])
        .collect();
    crate::test_support::stack_fillers(Vec::new(), &installed, Some(project), &[])
}

#[tokio::test]
async fn with_two_guards_and_none_chosen_no_key_is_handed_out_and_neither_is_asked() {
    let http = listing(Some("one"), &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("key-two-guards", Arc::clone(&http), false);
    let why = made(&ctx, &project, &two(&project, 1), "two")
        .await
        .err()
        .unwrap_or_default();
    for said in [
        "could not be told to refuse the new key",
        "stream-guard and another-guard",
        "lemonfiber wiring fill stream.guard stream-guard",
    ] {
        assert!(why.contains(said), "{said}: {why}");
    }
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn with_two_guards_and_none_chosen_the_seed_says_neither_was_handed_its_envelope() {
    let http = listing(Some("one"), &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("envelope-two-guards", Arc::clone(&http), false);
    let wirings = seed_envelope(
        &ctx,
        &two(&project, 1),
        Some(&project),
        &std::collections::BTreeSet::new(),
    )
    .await;
    assert!(
        matches!(state(&wirings, ENVELOPE), Some(State::Failed { detail })
            if detail.contains("stream-guard and another-guard")),
        "{wirings:?}"
    );
    assert!(envelopes(&http).is_empty());
}

#[tokio::test]
async fn a_guard_not_read_back_after_taking_a_new_key_stops_the_key() {
    let held = first("key-unread-first", 1).await;
    let http = listing(Some("one"), &[media::answered(&held), media::unavailable()]);
    let (ctx, project) = machine("key-unread", Arc::clone(&http), false);

    let untold = made(&ctx, &project, &at_minor(&project, 1), "two").await;

    assert!(
        untold
            .as_ref()
            .is_err_and(|why| why.contains("could not be told to refuse the new key")),
        "{untold:?}"
    );
    let sent: Vec<crate::ports::service::Guarded> = envelopes(&http)
        .into_iter()
        .filter_map(|sent| serde_json::from_value(sent).ok())
        .collect();
    assert_eq!(sent, vec![beside_two(&held)]);
}

#[tokio::test]
async fn a_media_server_that_cannot_be_asked_leaves_its_keys_unknown() {
    let http = listing(Some("one"), &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("keys-unasked", Arc::clone(&http), false);
    administered(&ctx, &project);
    let fillers = at_minor(&project, 1);
    let read = Box::pin(filed(&ctx, &fillers)).await;
    assert!(read.whole && !read.listings.is_empty());

    let _ = std::fs::remove_file(crate::plugin::key_file(&project, media::ADAPTER));
    let before = http.requests().len();
    let unread = Box::pin(filed(&ctx, &fillers)).await;

    assert!(unread.listings.is_empty());
    assert!(!unread.whole);
    assert_eq!(http.requests().len(), before);
}

#[tokio::test]
async fn with_two_guards_and_none_chosen_neither_is_named_as_beside_the_one_in_force() {
    let held = first("beside-none-first", 1).await;
    let http = listing(Some("one"), &[media::answered(&held)]);
    let (ctx, project) = machine("beside-none", Arc::clone(&http), false);
    let fillers = two(&project, 1);

    let beside = Box::pin(crate::app::keeping_out::beside(&ctx, &fillers)).await;

    assert!(beside.is_empty());
    assert!(http.requests().is_empty());
}

/// Two guards, the stack choosing the first, beside the media server.
fn the_stack_choosing(project: &std::path::Path) -> crate::wiring::Fillers {
    let guard = lemonfiber_contract::capabilities::stream::guard::CAPABILITY;
    let installed: Vec<crate::plugin::Installed> = media::moved()
        .into_iter()
        .chain([
            crate::test_support::a_stream_guard(1),
            crate::test_support::contracted("another", "another-guard", guard),
        ])
        .collect();
    crate::test_support::stack()
        .manifest()
        .map(|mut manifest| {
            manifest.services = Vec::new();
            manifest.wirings.push(lemonfiber_manifest::Wiring {
                by: crate::PRODUCT.to_owned(),
                asks: Some(guard.to_owned()),
                each: false,
                filled_by: Some(GUARD.to_owned()),
                to: None,
                why: Some("It is the one this stack brings".to_owned()),
            });
            crate::wiring::Fillers::of(
                &manifest,
                &installed,
                &crate::wiring::Chosen::default(),
                Some(project),
            )
        })
        .unwrap_or_default()
}

/// A change of rules and a new key reach the guard the stack chose as they do where it
/// stands alone, and nothing is asked of the one beside it.
#[tokio::test]
async fn a_guard_the_stack_chose_is_handed_every_change_with_another_beside_it() {
    let held = first("guard-holding", 1).await;
    let mut asked = Vec::new();
    for (name, beside) in [("guard-alone", false), ("guard-chosen", true)] {
        let rules = listing(
            Some("one"),
            &[Answer::reply(200, "null"), media::answered(&held)],
        );
        let (ctx, project) = machine(name, Arc::clone(&rules), false);
        let fillers = if beside {
            the_stack_choosing(&project)
        } else {
            at_minor(&project, 1)
        };
        let wirings = seed_envelope(
            &ctx,
            &fillers,
            Some(&project),
            &std::collections::BTreeSet::new(),
        )
        .await;
        assert!(
            state(&wirings, ENVELOPE).is_some_and(State::is_settled),
            "{name}: {wirings:?}"
        );
        assert_eq!(envelopes(&rules).len(), 1, "{name}");

        let keys = listing(
            Some("one"),
            &[media::answered(&held), media::answered(&beside_two(&held))],
        );
        let (ctx, project) = machine(&format!("{name}-key"), Arc::clone(&keys), false);
        let told = made(&ctx, &project, &fillers, "two").await;
        assert!(told.is_ok(), "{name}: {told:?}");
        assert_eq!(envelopes(&keys).len(), 1, "{name}");
        asked.push((
            format!("{:?}", rules.requests()),
            format!("{:?}", keys.requests()),
        ));
    }
    assert!(
        matches!(asked.as_slice(), [alone, beside] if alone == beside),
        "{asked:?}"
    );
}

mod between;
mod lasting;
