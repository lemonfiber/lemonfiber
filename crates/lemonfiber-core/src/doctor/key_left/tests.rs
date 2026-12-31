use super::{KeyLeftCheck, CHECK};
use crate::app::keys_handed::{Handed, KeysHanded};
use crate::app::Ctx;
use crate::config::paths::KEYS_HANDED;
use crate::doctor::acknowledged::{suppressing, Accepted};
use crate::doctor::open_accounts::tests::{machine, said};
use crate::doctor::{Check as _, Finding, Verdict};
use crate::error::State;
use crate::instant::Instant;

/// The SHA-256 a test puts on record, `first` repeated.
fn hash(first: char) -> String {
    std::iter::repeat_n(first, 64).collect()
}

/// A key on record in `ctx` at the server `server`, its SHA-256 `hash`.
fn handed(ctx: &Ctx, server: &str, hash: String) {
    let key = Handed {
        server: server.to_owned(),
        name: "The old server".to_owned(),
        hash,
        at: Instant::EPOCH,
    };
    crate::app::record::keep_beside(ctx, KEYS_HANDED, &KeysHanded { keys: vec![key] });
}

/// What the check finds on `ctx`, its stack running the decline service where `declining`.
async fn found(ctx: &Ctx, declining: bool) -> Vec<Finding> {
    let Ok(mut manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack of a test reads");
    };
    let id = crate::app::invite::declining::SERVICE;
    manifest.services.retain(|one| one.id != id);
    if declining {
        let mut service = manifest.services.first().cloned();
        if let Some(service) = &mut service {
            service.id = id.to_owned();
        }
        manifest.services.extend(service);
    }
    KeyLeftCheck::new(ctx.clone(), manifest).run().await
}

/// The key is named with its server, when it was handed out, what takes it away and how it is
/// taken out by hand, and stays named until the operator says that it is gone.
#[tokio::test]
async fn a_key_left_behind_is_named_until_somebody_says_it_is_gone() {
    let ctx = machine("key-left", Some(&[]));
    handed(&ctx, "elsewhere", hash('a'));

    let first = found(&ctx, true).await;

    let words = said(&first);
    let [(check, words)] = words.as_slice() else {
        unreachable!("one finding: {words:?}");
    };
    assert_eq!(check, "services.decline-key-left.elsewhere.aaaaaaaaaaaa");
    for part in [
        "DECLINE-2",
        "The old server",
        "1970-01-01",
        "lemonfiber seed",
        "remove the key called lemonfiber-decline",
        "lemonfiber doctor --accept services.decline-key-left.elsewhere.aaaaaaaaaaaa",
    ] {
        assert!(words.contains(part), "{part}: {words}");
    }
    let mut accepted = Accepted::new();
    accepted.accept(check);
    let quiet = |found: Vec<Finding>| {
        suppressing(found, &accepted).iter().all(|one| {
            matches!(&one.verdict, Verdict::Warn(problem) if problem.state == State::Suppressed)
        })
    };
    assert!(quiet(first));

    handed(&ctx, "elsewhere", hash('b'));
    assert!(
        !quiet(found(&ctx, true).await),
        "another key is another one"
    );
}

/// The key the service acts with now is not one left behind, and is one once the stack runs no
/// decline service any more.
#[tokio::test]
async fn the_key_in_use_is_not_named_while_it_is() {
    let ctx = machine("key-in-use", Some(&[]));
    handed(&ctx, crate::test_support::media::PLUGIN, hash('a'));

    assert_eq!(
        said(&found(&ctx, true).await),
        [(CHECK.to_owned(), "pass".to_owned())]
    );
    assert_ne!(
        said(&found(&ctx, false).await),
        [(CHECK.to_owned(), "pass".to_owned())]
    );
}

#[tokio::test]
async fn nothing_on_record_passes_and_a_record_that_cannot_be_read_does_not() {
    let ctx = machine("key-unrecorded", Some(&[]));
    assert_eq!(
        said(&found(&ctx, true).await),
        [(CHECK.to_owned(), "pass".to_owned())]
    );

    let at = crate::app::targets::beside_env(&ctx, KEYS_HANDED);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

    let words = said(&found(&ctx, true).await);
    assert!(words.iter().all(|(_, words)| words.starts_with("unknown")));
}
