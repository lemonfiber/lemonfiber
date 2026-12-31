//! The address the media server trusts to name the client, held to the guarded front
//! door's.

use super::*;
use crate::test_support::media;

/// The door's address on the network it reaches the media server on.
const DOOR: &str = "10.80.96.18";

/// A context asking the media server moved into its plugin as its administrator where
/// `administered` says.
fn proxies_ctx(name: &str, administered: bool, http: Arc<Fake>) -> Ctx {
    let at_scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("{name}-env"));
    let at = at_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&at);
    let _ = std::fs::create_dir_all(&at);
    let env = at.join(".env");
    let _ = std::fs::write(&env, "DATA_ROOT=/srv/media\n");
    let ctx = a_context()
        .holding(at_scratch)
        .settings(Settings {
            env_file: Some(env),
            ..Settings::default()
        })
        .build()
        .with_http(http);
    if administered {
        media::asking(ctx)
    } else {
        ctx
    }
}

/// A media server whose trusted list reads as `first`, then as `after` once written.
fn serving(first: &[&str], after: &[&str]) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (
            media::serve("known_proxies"),
            vec![media::answered(&first), media::answered(&after)],
        ),
        (media::serve("trust_only"), vec![media::taken()]),
        (media::serve("restart"), vec![media::taken()]),
    ])
}

const NOBODY: &[&str] = &[];
const THE_DOOR: &[&str] = &[DOOR];

/// The one wiring this pass reports, and whether it asked for a restart.
async fn seeded(ctx: &Ctx, http: &Fake, door: Option<String>) -> (Option<State>, bool) {
    let stack = vec![media_server_svc()];
    let wiring = super::super::proxies::seed_proxies(ctx, door, served(&stack).as_ref()).await;
    let restarted = http
        .requests()
        .iter()
        .any(|asked| asked.url.ends_with(media::serve("restart")));
    (wiring.map(|one| one.state), restarted)
}

/// A server trusting nobody is told to trust the door, and started again to read it.
#[tokio::test(start_paused = true)]
async fn a_server_trusting_nobody_trusts_the_door_and_starts_again() {
    let http = serving(NOBODY, THE_DOOR);
    let ctx = proxies_ctx("proxies-nobody", true, http.clone());
    let (state, restarted) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;
    assert_eq!(state, Some(State::Wired));
    assert!(restarted);
}

/// A server already trusting the door is left alone and not restarted.
#[tokio::test(start_paused = true)]
async fn a_server_already_trusting_the_door_is_left_running() {
    let http = serving(THE_DOOR, THE_DOOR);
    let ctx = proxies_ctx("proxies-already", true, http.clone());
    let (state, restarted) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;
    assert_eq!(state, Some(State::AlreadyWired));
    assert!(!restarted);
}

/// A server that keeps the door's address and was not started again does not trust it yet:
/// the next pass starts it, and the one after leaves it running.
#[tokio::test(start_paused = true)]
async fn a_server_not_started_again_is_started_by_the_next_pass() {
    let http = Fake::by_path_in_turn(vec![
        (
            media::serve("known_proxies"),
            vec![media::answered(&NOBODY), media::answered(&THE_DOOR)],
        ),
        (media::serve("trust_only"), vec![media::taken()]),
        (
            media::serve("restart"),
            vec![media::unavailable(), media::taken()],
        ),
    ]);
    let ctx = proxies_ctx("proxies-owed", true, http.clone());
    let mut came = Vec::new();
    for _ in 0..3 {
        came.extend(seeded(&ctx, &http, Some(DOOR.to_owned())).await.0);
    }
    assert!(
        !matches!(
            came.first(),
            None | Some(State::Wired | State::AlreadyWired)
        ),
        "{came:?}"
    );
    assert_eq!(
        came.get(1..),
        Some(&[State::Wired, State::AlreadyWired][..])
    );
}

/// A server whose restart cannot be told of or noted is told nothing, whatever it holds.
#[tokio::test(start_paused = true)]
async fn a_server_whose_restart_cannot_be_noted_is_left_as_it_is() {
    let http = serving(NOBODY, THE_DOOR);
    let ctx = proxies_ctx("proxies-unnoted", true, http.clone());
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::OWED_RESTARTS);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

    let (state, restarted) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert!(!restarted);
    let (again, _) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;
    assert!(matches!(again, Some(State::Failed { .. })), "{again:?}");
    let told = media::serve("trust_only");
    assert!(!http.requests().iter().any(|one| one.url.ends_with(told)));
}

/// A server whose restart can be read not to be owed, and not be noted, is told nothing.
#[tokio::test(start_paused = true)]
async fn a_server_whose_note_cannot_be_held_is_left_as_it_is() {
    let http = serving(NOBODY, THE_DOOR);
    let ctx = proxies_ctx("proxies-unheld", true, http.clone());
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::OWED_RESTARTS);
    let hold = at.map(|at| crate::config::held::beside(&at));
    assert!(hold.is_some_and(|hold| std::fs::create_dir_all(hold).is_ok()));

    let (state, restarted) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert!(!restarted);
    let told = media::serve("trust_only");
    assert!(!http.requests().iter().any(|one| one.url.ends_with(told)));
}

/// A rehearsal says what it would trust and writes nothing.
#[tokio::test(start_paused = true)]
async fn a_rehearsal_says_what_it_would_trust_and_writes_nothing() {
    let http = serving(NOBODY, THE_DOOR);
    let mut ctx = proxies_ctx("proxies-rehearsed", true, http.clone());
    ctx.dry_run = true;
    let (state, restarted) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;
    assert!(matches!(state, Some(State::WouldWire { ours: Some(ours), .. }) if ours == DOOR));
    assert!(!restarted);

    let unset = proxies_ctx("proxies-rehearsed-unset", false, serving(NOBODY, NOBODY));
    let mut unset = unset;
    unset.dry_run = true;
    let (state, _) = seeded(&unset, &http, Some(DOOR.to_owned())).await;
    assert!(matches!(state, Some(State::WouldWire { yours: None, .. })));
}

/// No door, or no administrator on a real run, is nothing to hold.
#[tokio::test(start_paused = true)]
async fn no_door_and_no_administrator_hold_nothing() {
    let http = serving(NOBODY, THE_DOOR);
    let ctx = proxies_ctx("proxies-no-door", true, http.clone());
    let (state, _) = seeded(&ctx, &http, None).await;
    assert_eq!(state, None);
    let ctx = proxies_ctx("proxies-no-admin", false, http.clone());
    let (state, _) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;
    assert_eq!(state, None);
}

/// A server that will not take the list is said as unreached.
#[tokio::test(start_paused = true)]
async fn a_server_that_will_not_answer_is_unreached() {
    let http = Fake::by_path(vec![(media::serve("known_proxies"), media::refusing())]);
    let ctx = proxies_ctx("proxies-unreached", true, http.clone());
    let (state, _) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;
    assert!(state.is_some_and(|state| !matches!(state, State::Wired | State::AlreadyWired)));
}

/// A server that does not come back after starting again is said as unreached, after
/// every read it was given.
#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_come_back_is_unreached() {
    let http = Fake::by_path_in_turn(vec![
        (
            media::serve("known_proxies"),
            [
                vec![media::answered(&NOBODY)],
                vec![media::unavailable(); 60],
            ]
            .concat(),
        ),
        (media::serve("trust_only"), vec![media::taken()]),
        (media::serve("restart"), vec![media::taken()]),
    ]);
    let ctx = proxies_ctx("proxies-gone", true, http.clone());
    let (state, restarted) = seeded(&ctx, &http, Some(DOOR.to_owned())).await;
    assert!(restarted);
    assert!(state.is_some_and(|state| !matches!(state, State::Wired | State::AlreadyWired)));
}
