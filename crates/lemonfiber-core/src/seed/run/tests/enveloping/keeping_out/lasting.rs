//! What a guard goes on refusing once a key was revoked, one the operator runs is told of, and
//! a second run changing the same envelope waits for.

use std::time::Duration;

use super::*;
use crate::ports::digest::sha256;

/// The SHA-256 of each of `keys`, as an envelope names them.
fn named(keys: &[&str]) -> Vec<String> {
    let mut named: Vec<String> = keys.iter().map(|key| sha256(key)).collect();
    named.sort_unstable();
    named
}

/// The keys each envelope handed over `http` names.
fn keys_handed(http: &Fake) -> Vec<Vec<String>> {
    envelopes(http)
        .into_iter()
        .filter_map(|sent| serde_json::from_value::<crate::ports::service::Guarded>(sent).ok())
        .map(|sent| sent.kept_out)
        .collect()
}

/// A media server listing `filed` in turn, and a guard enforcing `held` in turn.
fn filing(filed: &[&str], held: &[Answer]) -> Arc<Fake> {
    let filed = filed
        .iter()
        .flat_map(|key| [media::answered(&[key]), media::answered(&[key])])
        .collect();
    Fake::by_path_in_turn(vec![
        (media::serve("declared"), vec![media::answered(&fielded())]),
        (filed_as(), filed),
        (guarding(), held.to_vec()),
        (guard(), vec![Answer::reply(204, "")]),
    ])
}

/// A seed of the envelope with the guards of `fillers`.
async fn seeded(
    ctx: &Ctx,
    project: &std::path::Path,
    fillers: &crate::wiring::Fillers,
) -> Vec<Wiring> {
    let kept_off = std::collections::BTreeSet::new();
    Box::pin(seed_envelope(ctx, fillers, Some(project), &kept_off)).await
}

/// A restore makes a revoked key valid again, so the guard is told of it still once the media
/// server lists another in its place and the guard has forgotten it.
#[tokio::test]
async fn a_key_revoked_since_is_named_to_the_guard_still() {
    let http = filing(&["old", "new"], &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("lasting-revoked", Arc::clone(&http), false);
    administered(&ctx, &project);
    let fillers = at_minor(&project, 1);

    seeded(&ctx, &project, &fillers).await;
    seeded(&ctx, &project, &fillers).await;

    assert_eq!(
        keys_handed(&http),
        vec![named(&["old"]), named(&["new", "old"])]
    );
}

/// A run that holds the turn keeps a seed from reading, let alone writing, the envelope until
/// it is done.
#[tokio::test]
async fn an_envelope_is_read_and_handed_over_by_one_run_at_a_time() {
    let http = filing(&["one"], &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("lasting-turn", Arc::clone(&http), false);
    let fillers = at_minor(&project, 1);

    let held = turn(&ctx).await;
    assert!(held.is_ok());
    let waiting =
        tokio::time::timeout(Duration::from_millis(700), seeded(&ctx, &project, &fillers)).await;
    assert!(waiting.is_err(), "{waiting:?}");
    assert!(!http.asked_for(guarding()) && !http.asked_for(filed_as()));

    drop(held);
    seeded(&ctx, &project, &fillers).await;
    assert_eq!(keys_handed(&http).len(), 1);
}

/// A guard the operator declared unmanaged is asked nothing and told nothing: the key is made
/// all the same, and which one to refuse is said by its SHA-256, by the act and by a seed.
#[tokio::test]
async fn a_guard_declared_unmanaged_is_said_to_let_each_key_through_by_its_sha256() {
    let http = filing(&["one"], &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("lasting-unmanaged", Arc::clone(&http), false);
    let theirs = || std::collections::BTreeSet::from([GUARD.to_owned()]);
    let alone = at_minor(&project, 1).leaving(theirs());
    let beside = two(&project, 1).leaving(theirs());
    assert_eq!(crate::app::keeping_out::undecided(&beside), None);

    let said = made(&ctx, &project, &alone, "two").await;
    assert!(
        matches!(said.as_deref(), Ok([said]) if said.contains("unmanaged")
            && said.contains(&sha256("two"))
            && said.contains("unless you have it refuse it")),
        "{said:?}"
    );

    let wirings = seeded(&ctx, &project, &alone).await;
    let lines: Vec<&Wiring> = wirings
        .iter()
        .filter(|one| one.connection.starts_with(ENVELOPE))
        .collect();
    assert!(
        matches!(lines.as_slice(), [one] if one.connection != ENVELOPE
            && matches!(&one.state, State::Unmatched { reason }
                if reason.contains(&sha256("one")) && !reason.contains("lemonfiber seed"))),
        "{wirings:?}"
    );
    assert!(!http.asked_for(guarding()) && !http.asked_for(guard()));
}

/// With no key listed there is none to have an unmanaged guard refuse.
#[tokio::test]
async fn nothing_is_said_of_an_unmanaged_guard_while_no_key_is_listed() {
    let http = Fake::by_path(vec![(filed_as(), media::answered(&Vec::<String>::new()))]);
    let (ctx, project) = machine("lasting-unmanaged-none", Arc::clone(&http), false);
    let fillers = at_minor(&project, 1).leaving([GUARD.to_owned()].into());
    assert!(seeded(&ctx, &project, &fillers).await.is_empty());
}

/// Keys that could not be remembered are handed over and the envelope is not said to be done.
#[tokio::test]
async fn keys_that_cannot_be_remembered_fail_the_envelope_and_a_new_key() {
    let http = filing(&["one"], &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("lasting-unwritten", Arc::clone(&http), false);
    let record = crate::app::targets::beside_env(&ctx, crate::config::paths::MADE_KEYS);
    assert!(record.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

    let refused = made(&ctx, &project, &at_minor(&project, 1), "two").await;
    assert!(
        refused.is_err_and(|why| why.contains("could not remember the keys")),
        "a key nobody remembers is handed to nobody"
    );
    seeded(&ctx, &project, &at_minor(&project, 1)).await;
    assert_eq!(keys_handed(&http), vec![named(&["one"])]);

    let wanted = envelopes(&http)
        .into_iter()
        .find_map(|sent| serde_json::from_value::<crate::ports::service::Guarded>(sent).ok());
    let again = filing(&["one"], &[media::answered(&wanted)]);
    let ctx = ctx.with_http(Arc::clone(&again) as _);
    let wirings = seeded(&ctx, &project, &at_minor(&project, 1)).await;
    assert!(
        matches!(state(&wirings, ENVELOPE), Some(State::Failed { detail })
            if detail.contains("could not remember the keys")),
        "{wirings:?}"
    );
}

/// More keys than a guard looks for: the oldest is named to it no more, and that is said.
#[tokio::test]
async fn an_older_key_the_guard_is_told_of_no_more_is_said() {
    let http = filing(&["one"], &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("lasting-most", Arc::clone(&http), false);
    let most = lemonfiber_contract::capabilities::stream::KEPT_OUT_MOST;
    let filled = crate::app::keeping_out::made::changed(&ctx, |record| {
        let held: Vec<String> = (0..most).map(|one| sha256(&one.to_string())).collect();
        record.kept_already(&held);
    });
    assert!(filled.is_ok());

    let wirings = seeded(&ctx, &project, &at_minor(&project, 1)).await;

    let handed = keys_handed(&http);
    assert!(
        matches!(handed.as_slice(), [keys] if keys.len() == most
            && keys.contains(&sha256("one")) && !keys.contains(&sha256("0"))),
        "{handed:?}"
    );
    assert!(
        wirings
            .iter()
            .any(|one| matches!(&one.state, State::Unmatched { reason }
                if reason.contains("and 1 older"))),
        "{wirings:?}"
    );
}

/// A lock that cannot be written leaves the guard as it is, and the seed says why.
#[tokio::test(start_paused = true)]
async fn an_envelope_that_gets_no_turn_is_not_handed_over() {
    let http = filing(&["one"], &[Answer::reply(200, "null")]);
    let (ctx, project) = machine("lasting-no-turn", Arc::clone(&http), false);
    let locks = crate::app::targets::beside_env(&ctx, crate::config::paths::RUN_LOCKS);
    let lock = locks.unwrap_or_default().join("media-server-keys.turn");
    assert!(std::fs::create_dir_all(lock).is_ok());

    let wirings = seeded(&ctx, &project, &at_minor(&project, 1)).await;

    assert!(
        matches!(state(&wirings, ENVELOPE), Some(State::Skipped { reason })
            if reason.contains("cannot be written")),
        "{wirings:?}"
    );
    assert!(!http.asked_for(guarding()) && !http.asked_for(guard()));
}

/// What a seed that makes a key has to say of a guard that is told nothing is said aloud.
#[tokio::test]
async fn a_key_made_past_an_unmanaged_guard_is_said_aloud() {
    let http = filing(&["one"], &[Answer::reply(200, "null")]);
    let (mut ctx, project) = machine("lasting-aloud", Arc::clone(&http), false);
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    ctx.narrator = Arc::clone(&heard) as _;
    let fillers = at_minor(&project, 1).leaving([GUARD.to_owned()].into());
    let new = New {
        app: DECLINE_APP,
        server: &server(&project),
        key: "two",
    };
    let Ok(turn) = turn(&ctx).await else {
        unreachable!("nobody else holds the turn");
    };

    let kept = crate::seed::run::minted::kept_out(&ctx, &fillers, &new, &turn).await;

    assert_eq!(kept, Ok(()));
    let said = heard.said().join("\n");
    assert!(
        said.contains("unmanaged") && said.contains(&sha256("two")),
        "{said}"
    );
}
