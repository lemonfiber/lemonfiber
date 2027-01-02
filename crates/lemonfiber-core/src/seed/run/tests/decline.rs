//! The decline service's own media server key: minted for it alone, and handed over
//! through `invite.decline`.

use super::*;

mod ending;
mod leaving;

use crate::test_support::guards::Decline;
use crate::test_support::media;

/// The name the decline service's key is filed under.
const APP: &str = crate::app_keys::DECLINE_APP;

/// A stack with the media server, the request service and, where `declining`, the
/// decline service.
fn stack(declining: bool) -> Vec<lemonfiber_manifest::Service> {
    let mut services = vec![media_server_svc(), requests_svc()];
    if declining {
        let mut decline = manifest_service("decline", Some(5056));
        decline.provides =
            vec![lemonfiber_contract::capabilities::invite::decline::CAPABILITY.to_owned()];
        services.push(decline);
    }
    services
}

/// A media server filing `filed` under the decline service's name, minting `minted`, and
/// answering a mint and a revocation as taken where `written` and refused where not.
fn serving(filed: &[&str], minted: &str, written: bool) -> Arc<Fake> {
    serving_apart(filed, minted, written, written)
}

/// A media server filing `filed` under the decline service's name and minting `minted`,
/// taking a mint where `mints` and a revocation where `revokes`.
fn serving_apart(filed: &[&str], minted: &str, mints: bool, revokes: bool) -> Arc<Fake> {
    Fake::by_path(vec![
        (media::serve("filed_as"), media::answered(&filed)),
        (
            media::serve("mint"),
            if mints {
                media::answered(&minted)
            } else {
                media::refusing()
            },
        ),
        (
            media::serve("revoke"),
            if revokes {
                media::taken()
            } else {
                media::refusing()
            },
        ),
    ])
}

/// Whether `http` was asked to mint a key.
fn minted_on(http: &Fake) -> bool {
    http.asked_for(media::serve("mint"))
}

/// A stack directory beside a decline service holding `held` as its key, where it holds
/// one, and a context asking the media server moved into its plugin as its administrator
/// where `administered` says, answering over `http`.
fn decline_ctx(
    name: &str,
    administered: bool,
    held: Option<&str>,
    http: Arc<Fake>,
) -> (Ctx, std::path::PathBuf, Arc<Decline>) {
    decline_ctx_beside(
        name,
        administered,
        held.map_or_else(Decline::default, |held| Decline::holding(held, &[])),
        http,
    )
}

/// The same, beside `decline`.
fn decline_ctx_beside(
    name: &str,
    administered: bool,
    decline: Decline,
    http: Arc<Fake>,
) -> (Ctx, std::path::PathBuf, Arc<Decline>) {
    let at_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let at = at_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::create_dir_all(&at);
    let env = at.join(".env");
    let _ = std::fs::write(&env, "DATA_ROOT=/srv/media\n");
    let ctx = a_context()
        .holding(at_scratch)
        .environment(crate::platform::Environment::LinuxNative)
        .settings(Settings {
            env_file: Some(env),
            ..Settings::default()
        })
        .build()
        .with_http(http);
    let ctx = if administered {
        media::asking(ctx)
    } else {
        ctx
    };
    let decline = Arc::new(decline);
    (
        crate::test_support::declined(ctx, &at, &decline),
        at,
        decline,
    )
}

/// The stack's `services` written at `project`, its media server and its request service
/// moved into their plugins, and the decline service standing in for its own where it runs
/// one.
fn guarded(
    services: Vec<lemonfiber_manifest::Service>,
    project: &std::path::Path,
) -> crate::wiring::Fillers {
    let installed: Vec<_> = media::moved()
        .into_iter()
        .chain(REQUESTS.installed())
        .collect();
    super::guarded_beside(services, &installed, project)
}

/// The one wiring the step reports, and the keys it revoked.
async fn seeded(
    ctx: &Ctx,
    http: &Fake,
    declining: bool,
    project: &std::path::Path,
) -> (Option<State>, Vec<String>) {
    seeded_over(ctx, http, declining, &guarded(stack(declining), project)).await
}

/// The same, over `fillers`.
async fn seeded_over(
    ctx: &Ctx,
    http: &Fake,
    declining: bool,
    fillers: &crate::wiring::Fillers,
) -> (Option<State>, Vec<String>) {
    let wiring = super::super::decline::seed_decline_key(ctx, &stack(declining), fillers).await;
    let revoked = http
        .requests()
        .into_iter()
        .filter(|asked| asked.url.ends_with(media::serve("revoke")))
        .filter_map(|asked| serde_json::from_str::<serde_json::Value>(asked.body.as_deref()?).ok())
        .filter_map(|asked| asked.get("key")?.as_str().map(str::to_owned))
        .collect();
    (wiring.map(|one| one.state), revoked)
}

/// A stack with no key for the service mints one, files it under the service's name and
/// hands it to the service.
#[tokio::test]
async fn a_key_is_minted_and_handed_to_the_service() {
    let http = serving(&[], "fresh", true);
    let (ctx, at, decline) = decline_ctx("decline-key-minted", true, None, http.clone());

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(decline.key().as_deref(), Some("fresh"));
    assert!(revoked.is_empty(), "{revoked:?}");
    assert!(
        http.requests()
            .iter()
            .any(|asked| asked.url.ends_with(media::serve("filed_as"))
                && asked.body.as_deref() == Some(format!(r#"{{"app":"{APP}"}}"#).as_str()))
    );
}

/// A key the service holds and the media server lists is left as it is.
#[tokio::test]
async fn a_key_both_sides_hold_is_left_alone() {
    let http = serving(&["kept"], "fresh", true);
    let (ctx, at, _) = decline_ctx("decline-key-kept", true, Some("kept"), http.clone());

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(state, Some(State::AlreadyWired));
    assert!(revoked.is_empty(), "{revoked:?}");
}

/// A key filed under the service's name that the service does not hold is held by
/// nothing, and is revoked; the one the service holds stays.
#[tokio::test]
async fn a_key_nothing_holds_is_revoked() {
    let http = serving(&["stray", "kept"], "fresh", true);
    let (ctx, at, decline) = decline_ctx("decline-key-stray", true, Some("kept"), http.clone());

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(revoked, vec!["stray".to_owned()]);
    assert_eq!(decline.key().as_deref(), Some("kept"));
}

/// A key the service holds that the media server no longer lists is replaced, and what was
/// filed before the replacement is revoked once the new key is handed over.
#[tokio::test]
async fn a_key_the_media_server_dropped_is_replaced() {
    let http = serving(&["stray"], "fresh", true);
    let (ctx, at, decline) = decline_ctx("decline-key-dropped", true, Some("gone"), http.clone());

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(decline.key().as_deref(), Some("fresh"));
    assert_eq!(revoked, vec!["stray".to_owned()]);
}

/// What the service holds is told by its hash: two keys whose short fingerprints match are
/// still two keys, and only the one it holds is kept.
#[tokio::test]
async fn a_key_is_told_from_one_sharing_its_short_fingerprint() {
    const HELD: &str = "000000000000031d";
    const TWIN: &str = "00000000000008d8";
    assert_eq!(
        crate::ports::fingerprint(HELD),
        crate::ports::fingerprint(TWIN)
    );
    let http = serving(&[TWIN, HELD], "fresh", true);
    let (ctx, at, decline) = decline_ctx("decline-key-twins", true, Some(HELD), http.clone());

    let (state, revoked) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(decline.key().as_deref(), Some(HELD));
    assert_eq!(revoked, vec![TWIN.to_owned()]);
}

/// A plugin nobody vouches for filling `invite.decline` is handed no media server key:
/// the key administers the whole server, so nothing is minted for it.
#[tokio::test]
async fn a_stranger_filling_decline_is_handed_no_key() {
    let http = serving(&[], "fresh", true);
    let (ctx, at, decline) = decline_ctx("decline-key-stranger", true, None, http.clone());
    let services = vec![
        media_server_svc(),
        requests_svc(),
        manifest_service("decline", Some(5056)),
    ];
    let stranger = crate::test_support::an_installed(
        "their-decline",
        vec![crate::test_support::a_placed(
            "their-decline",
            &[lemonfiber_contract::capabilities::invite::decline::CAPABILITY],
            Some(5057),
        )],
    );
    let installed: Vec<_> = media::moved().into_iter().chain([stranger]).collect();
    let fillers = super::fillers_beside(services.clone(), &installed, &at);

    let wiring = super::super::decline::seed_decline_key(&ctx, &services, &fillers).await;

    assert!(
        matches!(
            wiring.map(|one| one.state),
            Some(State::Skipped { reason }) if reason.contains("may be handed to")
        ),
        "a stranger was not refused the key as a stranger"
    );
    assert!(!minted_on(&http), "a key was minted for a stranger");
    assert_eq!(decline.key(), None);
}

/// The media server's key crosses to the stack's own decline service and to a first-party
/// one, and never to a stranger's.
#[test]
fn the_media_servers_key_crosses_only_where_any_of_its_credentials_may() {
    use crate::app::invite::declining::may_hold;
    use crate::test_support::{a_placed, an_installed, first_party};

    let at = std::path::Path::new("/stack");
    let without = vec![media_server_svc(), requests_svc()];
    let holds = |fillers: &crate::wiring::Fillers| {
        fillers
            .service(&media_server_svc().id)
            .is_some_and(|server| may_hold(fillers, server))
    };

    assert!(holds(&super::fillers_at(stack(true), at)));

    let stranger = an_installed(
        "their-decline",
        vec![a_placed(
            "their-decline",
            &[lemonfiber_contract::capabilities::invite::decline::CAPABILITY],
            Some(5057),
        )],
    );
    assert!(!holds(&super::fillers_trusting(
        without.clone(),
        std::slice::from_ref(&stranger),
        at,
        &[]
    )));

    let mut vouched = stranger;
    vouched.manifest = crate::test_support::CONTRACTED_MANIFEST.to_owned();
    vouched.tree = crate::test_support::A_TREE.to_owned();
    assert!(holds(&super::fillers_trusting(
        without,
        &[vouched],
        at,
        &first_party("their-decline")
    )));
}

/// A first-party decline service that speaks its contract but cannot be asked over it is
/// handed no key, and nothing is minted for it.
#[tokio::test]
async fn a_decline_service_that_cannot_be_asked_is_handed_no_key() {
    let http = serving(&[], "fresh", true);
    let (ctx, at, _) = decline_ctx("decline-key-unasked", true, None, http.clone());
    let services = vec![
        media_server_svc(),
        requests_svc(),
        manifest_service("decline", Some(5056)),
    ];
    let theirs = crate::test_support::contracted(
        "their-decline",
        "their-decline",
        lemonfiber_contract::capabilities::invite::decline::CAPABILITY,
    );
    let installed: Vec<_> = media::moved().into_iter().chain([theirs]).collect();
    let trusted: Vec<_> = crate::test_support::first_party("their-decline")
        .into_iter()
        .chain(crate::plugin::first_party::EMBEDDED.iter().copied())
        .collect();
    let fillers = super::fillers_trusting(services.clone(), &installed, &at, &trusted);

    let wiring = super::super::decline::seed_decline_key(&ctx, &services, &fillers).await;

    assert!(
        matches!(
            wiring.map(|one| one.state),
            Some(State::Skipped { reason }) if reason.contains("cannot be asked over its contract")
        ),
        "a decline service that cannot be asked was not said to be"
    );
    assert!(
        !minted_on(&http),
        "a key was minted for a service that cannot be asked"
    );
}

/// A stack that no longer runs the service has every key filed under its name revoked.
#[tokio::test]
async fn removing_the_service_revokes_its_key() {
    let http = serving(&["kept"], "fresh", true);
    let (ctx, at, _) = decline_ctx("decline-key-retired", true, Some("kept"), http.clone());

    let (state, revoked) = seeded(&ctx, &http, false, &at).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(revoked, vec!["kept".to_owned()]);
}

/// A stack that never ran the service, with nothing filed under its name, says nothing.
#[tokio::test]
async fn a_stack_without_the_service_and_no_key_says_nothing() {
    let http = serving(&[], "fresh", true);
    let (ctx, at, _) = decline_ctx("decline-key-none", true, None, http.clone());

    let (state, _) = seeded(&ctx, &http, false, &at).await;

    assert_eq!(state, None);
}

/// A rehearsal mints nothing, writes nothing and revokes nothing, and says so in counts.
#[tokio::test]
async fn a_rehearsal_mints_writes_and_revokes_nothing() {
    for (name, declining, keys, held_now, expected) in [
        (
            "decline-key-would-mint",
            true,
            &[][..],
            None,
            State::WouldWire {
                yours: None,
                ours: None,
            },
        ),
        (
            "decline-key-would-revoke",
            true,
            &["stray", "kept"][..],
            Some("kept"),
            State::WouldWire {
                yours: Some(format!("one key filed as {APP}")),
                ours: Some(format!("one key filed as {APP}")),
            },
        ),
        (
            "decline-key-would-retire",
            false,
            &["one", "two"][..],
            None,
            State::WouldWire {
                yours: Some(format!("2 keys filed as {APP}")),
                ours: Some(format!("no key filed as {APP}")),
            },
        ),
    ] {
        let http = serving(keys, "fresh", true);
        let (mut ctx, at, decline) = decline_ctx(name, true, held_now, http.clone());
        ctx.dry_run = true;

        let (state, revoked) = seeded(&ctx, &http, declining, &at).await;

        assert_eq!(state, Some(expected), "{name}");
        assert!(revoked.is_empty(), "{name}: {revoked:?}");
        assert!(!minted_on(&http), "{name}");
        assert_eq!(decline.key().as_deref(), held_now, "{name}");
    }
}

/// A rehearsal before the first run, when the identity step would mint the
/// administrator, says it would mint the key; a server lemonfiber does not administer
/// is left alone, and so is a stack without the service.
#[tokio::test]
async fn without_an_administrator_only_a_rehearsal_says_anything() {
    let http = serving(&[], "fresh", true);
    let (mut ctx, at, _) = decline_ctx("decline-key-unadministered", false, None, http.clone());

    assert_eq!(seeded(&ctx, &http, true, &at).await.0, None);
    ctx.dry_run = true;
    assert_eq!(seeded(&ctx, &http, false, &at).await.0, None);
    assert_eq!(
        seeded(&ctx, &http, true, &at).await.0,
        Some(State::WouldWire {
            yours: None,
            ours: None,
        })
    );
    assert!(http.requests().is_empty());
}

/// A stack with no media server has no key to hold.
#[tokio::test]
async fn a_stack_without_a_media_server_holds_no_key() {
    let http = serving(&[], "fresh", true);
    let (ctx, _, _) = decline_ctx("decline-key-no-jellyfin", true, None, http.clone());
    let services = vec![manifest_service("decline", Some(5056))];

    let wiring = super::super::decline::seed_decline_key(
        &ctx,
        &services,
        &super::fillers_of(services.clone()),
    )
    .await;

    assert!(wiring.is_none());
}

/// The media server refusing the key list, the mint or a revocation is reported, never
/// called done.
#[tokio::test]
async fn a_refusal_is_reported() {
    let unlisted = Fake::by_path(vec![(media::serve("filed_as"), media::refusing())]);
    let (ctx, at, _) = decline_ctx("decline-key-unlisted", true, None, unlisted.clone());
    let (state, _) = seeded(&ctx, &unlisted, true, &at).await;
    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    // Without the service, an unreadable key list is nothing this stack asked about.
    let (state, _) = seeded(&ctx, &unlisted, false, &at).await;
    assert_eq!(state, None);

    for (name, filed, held_now, declining) in [
        ("decline-key-unminted", &[][..], None, true),
        (
            "decline-key-unrevoked",
            &["stray", "kept"][..],
            Some("kept"),
            true,
        ),
        ("decline-key-unretired", &["kept"][..], Some("kept"), false),
        ("decline-key-unreplaced", &["stray"][..], None, true),
    ] {
        let http = serving(filed, "fresh", false);
        let (ctx, at, _) = decline_ctx(name, true, held_now, http.clone());

        let (state, _) = seeded(&ctx, &http, declining, &at).await;

        assert!(
            matches!(state, Some(State::Failed { .. })),
            "{name}: {state:?}"
        );
    }
}

/// A minted key that cannot be handed over is revoked again at once, so nothing is left
/// on the server that nothing holds.
#[tokio::test]
async fn a_key_that_cannot_be_handed_over_is_revoked_again() {
    for (name, minted, refused) in [
        ("decline-key-unwritable", "fresh", true),
        ("decline-key-two-words", "two words", false),
    ] {
        let http = serving(&[], minted, true);
        let told = if refused {
            Decline::default().refusing(&["hold"])
        } else {
            Decline::default()
        };
        let (ctx, at, decline) = decline_ctx_beside(name, true, told, http.clone());

        let (state, revoked) = seeded(&ctx, &http, true, &at).await;

        assert!(
            matches!(state, Some(State::Failed { .. })),
            "{name}: {state:?}"
        );
        assert_eq!(revoked.len(), 1, "{name}: {revoked:?}");
        assert_eq!(decline.key(), None, "{name}");
    }
}

/// A mint answered with no key hands nothing over.
#[tokio::test]
async fn a_mint_answered_with_no_key_hands_nothing_over() {
    let http = serving(&[], "", true);
    let (ctx, at, decline) = decline_ctx("decline-key-unseen", true, None, http.clone());

    let (state, _) = seeded(&ctx, &http, true, &at).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert_eq!(decline.key(), None);
}

/// A key handed over whose predecessor the media server will not revoke is said, not called
/// done; the service keeps the new key.
#[tokio::test]
async fn a_replaced_key_the_server_will_not_revoke_is_said() {
    let http = serving_apart(&["stray"], "fresh", true, false);
    let (ctx, at, decline) = decline_ctx("decline-key-unrevoked-after", true, None, http.clone());

    let (state, _) = seeded(&ctx, &http, true, &at).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert_eq!(decline.key().as_deref(), Some("fresh"));
}

/// A key the service holds with pins that are not the certificate kept for the media
/// server's internal TLS port is handed to it again with that certificate's pin, which
/// a rehearsal only says, and once it holds them both it is left alone.
#[tokio::test]
async fn a_key_held_with_other_pins_is_handed_again_with_the_certificate_kept() {
    let http = serving(&["kept"], "fresh", true);
    let (ctx, at, decline) = decline_ctx("decline-key-repinned", true, Some("kept"), http.clone());
    let made = crate::certificate::internal::kept_or_made(
        &lemonfiber_adapters::Disk,
        &at.join("config").join("jellyfin"),
        "jellyfin",
    );
    let Ok(made) = made else {
        unreachable!("the internal certificate is made: {made:?}");
    };
    let fillers = guarded(stack(true), &at);
    let seed = |ctx: &Ctx| {
        let ctx = ctx.clone();
        let fillers = fillers.clone();
        async move {
            super::super::decline::seed_decline_key(&ctx, &stack(true), &fillers)
                .await
                .map(|one| one.state)
        }
    };
    let pins = || decline.pins();

    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;
    assert!(matches!(
        seed(&rehearsing).await,
        Some(State::WouldWire { ours: Some(ours), .. }) if ours == made.fingerprint
    ));
    assert!(pins().is_empty(), "a rehearsal hands nothing");

    assert_eq!(seed(&ctx).await, Some(State::Wired));
    assert_eq!(pins(), vec![made.fingerprint.clone()]);
    assert_eq!(decline.key().as_deref(), Some("kept"));
    assert!(!minted_on(&http));

    assert_eq!(seed(&ctx).await, Some(State::AlreadyWired));

    let _ = std::fs::write(
        at.join("config")
            .join("jellyfin")
            .join(crate::certificate::internal::NEXT),
        "not a certificate",
    );
    assert!(matches!(seed(&ctx).await, Some(State::Failed { .. })));
    assert_eq!(pins(), vec![made.fingerprint.clone()]);
}

/// A key that cannot be handed again with the certificate's pin is reported, never called
/// done, and nothing filed beside it is revoked.
#[tokio::test]
async fn a_key_that_cannot_be_handed_again_with_its_pin_is_reported() {
    let http = serving(&["kept", "stray"], "fresh", true);
    let (ctx, at, decline) = decline_ctx_beside(
        "decline-key-unrepinned",
        true,
        Decline::holding("kept", &[]).refusing(&["hold"]),
        http.clone(),
    );
    let made = crate::certificate::internal::kept_or_made(
        &lemonfiber_adapters::Disk,
        &at.join("config").join("jellyfin"),
        "jellyfin",
    );
    assert!(made.is_ok(), "{made:?}");
    let state =
        super::super::decline::seed_decline_key(&ctx, &stack(true), &guarded(stack(true), &at))
            .await
            .map(|one| one.state);
    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert!(!http.asked_for(media::serve("revoke")));
    assert!(decline.pins().is_empty());
}

/// The decline service as the one holder of a media server credential: a replacement the
/// media server does not yet present keeps it holding both pins, and the next seed that
/// finds it presented withdraws the old one and hands the new one alone.
#[tokio::test(start_paused = true)]
async fn a_replacement_reaches_the_decline_service_before_the_old_pin_is_withdrawn() {
    let ready = (
        "/lemonfiber/adapter/v1/ready",
        vec![lemonfiber_fixtures::http::Answer::reply(200, "true")],
    );
    let http = Fake::by_path_in_turn(vec![
        (media::serve("filed_as"), vec![media::answered(&["kept"])]),
        (media::serve("revoke"), vec![media::taken()]),
        (
            media::serve("serve_tls"),
            vec![media::taken(), media::refusing(), media::taken()],
        ),
        ready,
    ]);
    let (mut ctx, at, decline) = decline_ctx("decline-replaced", true, Some("kept"), http.clone());
    ctx.settings.stack_dir = Some(at.join("stack"));
    let config = at.join("config").join("jellyfin");
    let Ok(old) =
        crate::certificate::internal::kept_or_made(&lemonfiber_adapters::Disk, &config, "jellyfin")
    else {
        unreachable!("the internal certificate is made");
    };
    let services = stack(true);
    let fillers = guarded(stack(true), &at);
    let Some(server) = crate::app::targets::MediaServer::of(&fillers) else {
        unreachable!("the moved media server fills the identity source");
    };
    let at_stack = crate::seed::run::replacing::Stack {
        services: &services,
        fillers: &fillers,
    };
    let pins = || decline.pins();

    let first = crate::seed::run::replacing::replaced(&ctx, at_stack, &server).await;

    let kept = crate::certificate::internal::replacing(&lemonfiber_adapters::Disk, &config)
        .unwrap_or_default();
    let Some(new) = kept.current.clone() else {
        unreachable!("the replacement is in place: {first:?}");
    };
    assert_eq!(kept.previous, Some(old.clone()), "{first:?}");
    assert!(pins().contains(&old.fingerprint) && pins().contains(&new.fingerprint));

    let second = crate::seed::run::replacing::advanced(&ctx, at_stack, Some(&server)).await;

    let kept = crate::certificate::internal::replacing(&lemonfiber_adapters::Disk, &config)
        .unwrap_or_default();
    assert_eq!((kept.next, kept.previous), (None, None), "{second:?}");
    assert_eq!(pins(), vec![new.fingerprint.clone()]);
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;
    let _ = crate::certificate::internal::staged(&lemonfiber_adapters::Disk, &config, "jellyfin");
    let rehearsed =
        crate::seed::run::replacing::advanced(&rehearsing, at_stack, Some(&server)).await;
    assert!(rehearsed.iter().any(|one| matches!(
        &one.state,
        State::WouldWire { ours: Some(ours), .. } if ours.contains("the decline service is handed")
    )));
}

/// The service is told which server it acts on, in which API and at which port, and is told
/// again where that is another one than it holds.
#[tokio::test]
async fn the_service_is_told_which_server_it_acts_on() {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    declared.ports.internal_tls = Some(8920);
    let http = Fake::by_path(vec![
        (media::serve("filed_as"), media::answered(&["kept"])),
        (media::serve("declared"), media::answered(&declared)),
    ]);
    let (ctx, at, decline) = decline_ctx("decline-key-told", true, Some("kept"), http.clone());

    let (state, _) = seeded(&ctx, &http, true, &at).await;
    let (again, _) = seeded(&ctx, &http, true, &at).await;

    assert_eq!(
        (state, again),
        (Some(State::Wired), Some(State::AlreadyWired))
    );
    let told = crate::ports::service::Declining::held(decline.as_ref())
        .await
        .ok()
        .flatten()
        .and_then(|held| held.server);
    assert!(
        told.as_ref().is_some_and(
            |server| server.native == "jellyfin" && server.address == "https://jellyfin:8920"
        ),
        "{told:?}"
    );
}

/// A decline service from before personal links is handed its key and is not told which server it
/// acts on, which it would refuse: what it cannot do is said where somebody is invited.
#[tokio::test]
async fn a_service_from_before_links_is_handed_its_key_alone() {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    declared.ports.internal_tls = Some(8920);
    let http = Fake::by_path(vec![
        (media::serve("filed_as"), media::answered(&["kept"])),
        (media::serve("declared"), media::answered(&declared)),
    ]);
    let (ctx, at, decline) = decline_ctx("decline-key-older", true, Some("kept"), http.clone());
    let mut older = a_contracted_decline();
    for placed in &mut older.services {
        placed.speaks = vec!["invite.decline@1".to_owned()];
    }
    let installed: Vec<_> = media::moved().into_iter().chain([older]).collect();
    let trusted = super::beside_the_bundle(&DECLINE_TRUSTED);
    let fillers = super::fillers_trusting(stack(true), &installed, &at, &trusted);

    let (state, revoked) = seeded_over(&ctx, &http, true, &fillers).await;

    assert!(
        matches!(state, Some(State::Wired | State::AlreadyWired)),
        "{state:?}"
    );
    assert!(revoked.is_empty(), "{revoked:?}");
    let told = crate::ports::service::Declining::held(decline.as_ref()).await;
    assert!(
        told.is_ok_and(|held| held.is_some_and(|held| held.server.is_none())),
        "an older service was told of a server"
    );
}

/// Which server a decline service declaring `spoken` was told it acts on.
async fn told_as(tag: &str, spoken: &str) -> Option<crate::ports::service::ActedOn> {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    declared.ports.internal_tls = Some(8920);
    let http = Fake::by_path(vec![
        (media::serve("filed_as"), media::answered(&["kept"])),
        (media::serve("declared"), media::answered(&declared)),
    ]);
    let (ctx, at, decline) = decline_ctx(tag, true, Some("kept"), http.clone());
    let mut speaking = a_contracted_decline();
    for placed in &mut speaking.services {
        placed.speaks = vec![spoken.to_owned()];
    }
    let installed: Vec<_> = media::moved().into_iter().chain([speaking]).collect();
    let trusted = super::beside_the_bundle(&DECLINE_TRUSTED);
    let fillers = super::fillers_trusting(stack(true), &installed, &at, &trusted);

    let (state, _) = seeded_over(&ctx, &http, true, &fillers).await;

    assert!(
        matches!(state, Some(State::Wired | State::AlreadyWired)),
        "{state:?}"
    );
    let told = crate::ports::service::Declining::held(decline.as_ref()).await;
    told.ok().flatten().and_then(|held| held.server)
}

/// On a media server of the stack a decline service may take over everybody's locks, and is told
/// so where it knows to be.
#[tokio::test]
async fn a_service_is_told_it_may_take_over_everybodys_locks() {
    let told = told_as("decline-locks", "invite.decline@1.2").await;
    assert_eq!(
        told.and_then(|server| server.locks),
        Some(crate::ports::service::LocksOf::Everybody)
    );
    let older = told_as("decline-locks-older", "invite.decline@1.1").await;
    assert!(older.is_some_and(|server| server.locks.is_none()));
}
