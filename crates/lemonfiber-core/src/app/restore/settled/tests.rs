use lemonfiber_contract::adapter::EVENTS_KEY_FILE;
use lemonfiber_fixtures::scratch::Scratch;

use super::{Became, Settled};
use crate::app::Ctx;
use crate::config::paths::{METRICS_RENDERER, NOTIFY_EVENTS};
use crate::credential::{Opens, Renewed};
use crate::notify::events::minted;
use crate::plugin::{Installed, Register};
use crate::ports::digest::sha256;
use crate::test_support::letting::{a_renderer, RENDERER, RENDERER_ADAPTER};
use crate::test_support::Holds as _;
use crate::test_support::{a_context, a_placed, an_installed};

/// The service that tells the core what happened.
const TELLING: &str = "sonarr-adapter";

/// The plugin that brings [`TELLING`].
fn a_curator() -> Installed {
    let mut adapter = a_placed(TELLING, &[], Some(8080));
    adapter.speaks = vec!["library.curate@1".to_owned()];
    adapter.fronts = Some("sonarr".to_owned());
    an_installed("sonarr", vec![a_placed("sonarr", &[], None), adapter])
}

/// A machine holding the curator and the renderer.
fn machine(name: &str) -> Ctx {
    let dir = Scratch::new(name);
    let mut ctx = a_context().build();
    ctx.settings.env_file = Some(dir.join(".env"));
    ctx.settings.stack_dir = Some(dir.join("stack"));
    let mut register = Register::empty();
    for one in [a_curator(), a_renderer()] {
        assert!(register.record(one).is_ok());
    }
    let kept = register.to_json().unwrap_or_default();
    assert!(std::fs::write(dir.join(crate::config::paths::PLUGINS), kept).is_ok());
    let held = crate::app::project::directory(&ctx).unwrap_or_default();
    assert!(std::fs::create_dir_all(held.join("config").join(TELLING)).is_ok());
    ctx.holding(dir)
}

/// Write `key` where the curator's adapter came back with it.
fn came_back_with(ctx: &Ctx, key: &str) {
    let held = crate::app::project::directory(ctx).unwrap_or_default();
    let at = held.join("config").join(TELLING).join(EVENTS_KEY_FILE);
    assert!(std::fs::write(at, format!("{key}\n")).is_ok());
}

/// What a restore of `service` alone says of each key.
async fn said(ctx: &Ctx, service: &str) -> Vec<(String, Opens, Became)> {
    Settled::replaced(ctx, service)
        .await
        .keys
        .into_iter()
        .map(|one| (one.key.service, one.key.opens, one.became))
        .collect()
}

#[tokio::test]
async fn a_service_that_comes_back_with_the_key_it_has_is_not_spoken_of() {
    let ctx = machine("settled-same");
    came_back_with(&ctx, &minted(&ctx, TELLING).unwrap_or_default());

    assert_eq!(said(&ctx, TELLING).await, []);
}

#[tokio::test]
async fn a_service_that_never_had_a_key_is_not_spoken_of() {
    let ctx = machine("settled-never");

    for service in [TELLING, RENDERER, RENDERER_ADAPTER, "sonarr"] {
        assert_eq!(said(&ctx, service).await, [], "{service}");
    }
}

#[tokio::test]
async fn a_key_replaced_since_the_backup_is_said_by_its_services_name() {
    let ctx = machine("settled-replaced");
    assert!(minted(&ctx, TELLING).is_ok());
    let replaced = [(TELLING.to_owned(), Opens::Events, Became::Replaced)];
    assert_eq!(
        said(&ctx, TELLING).await,
        replaced,
        "it came back with none"
    );

    came_back_with(&ctx, "an older key");

    assert_eq!(said(&ctx, TELLING).await, replaced);
    let renewed = Settled::replaced(&ctx, TELLING).await.keys;
    assert!(renewed.iter().all(|one| one.key.renewed == Renewed::Seed));
    assert_eq!(
        said(&ctx, "sonarr").await,
        [],
        "what its adapter fronts holds no key"
    );
}

#[tokio::test]
async fn a_key_dropped_since_the_backup_is_not_said_to_have_been_replaced() {
    let ctx = machine("settled-dropped");
    let key = minted(&ctx, TELLING).unwrap_or_default();
    assert!(crate::notify::events::forgotten(&ctx, &[TELLING]).is_ok());
    came_back_with(&ctx, &key);

    assert_eq!(
        said(&ctx, TELLING).await,
        [(TELLING.to_owned(), Opens::Events, Became::Dropped)]
    );
}

#[tokio::test]
async fn a_key_that_cannot_be_compared_is_said_to_be_untold_with_why() {
    let ctx = machine("settled-untold");
    let at = |file: &str| crate::app::targets::beside_env(&ctx, file).unwrap_or_default();
    let drawn = serde_json::json!({
        "schema": 1,
        "written_by": "0.1.0",
        "key": sha256("the renderer's key"),
        "of": RENDERER_ADAPTER,
    });
    assert!(std::fs::write(at(METRICS_RENDERER), drawn.to_string()).is_ok());
    assert!(std::fs::write(at(NOTIFY_EVENTS), "{").is_ok());

    for service in [RENDERER, RENDERER_ADAPTER] {
        assert_eq!(
            said(&ctx, service).await,
            [(RENDERER_ADAPTER.to_owned(), Opens::Metrics, Became::Untold)],
            "{service}"
        );
    }
    let telling = Settled::replaced(&ctx, TELLING).await.keys;
    assert!(
        matches!(telling.as_slice(), [one] if one.became == Became::Untold
            && one.why.as_ref().is_some_and(|why| why.contains(NOTIFY_EVENTS))),
        "{telling:?}"
    );
}

#[tokio::test]
async fn a_restore_of_one_service_changes_no_key() {
    let ctx = machine("settled-untouched");
    let key = minted(&ctx, TELLING).unwrap_or_default();
    assert!(minted(&ctx, "another").is_ok());
    came_back_with(&ctx, "an older key");

    assert_eq!(said(&ctx, TELLING).await.len(), 1);

    let kept = crate::notify::events::digest_of(&ctx, TELLING);
    assert_eq!(kept.unwrap_or_default(), Some(sha256(&key)));
    assert!(crate::notify::events::digest_of(&ctx, "another").is_ok_and(|kept| kept.is_some()));
}

#[tokio::test]
async fn a_record_of_plugins_that_does_not_read_is_said_and_names_no_key() {
    let ctx = machine("settled-unread");
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(std::fs::write(at.unwrap_or_default(), "{").is_ok());

    let settled = Settled::replaced(&ctx, TELLING).await;

    assert!(settled.keys.is_empty() && settled.unread.is_some());
}

#[tokio::test]
async fn a_renderer_whose_key_does_not_read_is_untold_with_why() {
    let ctx = machine("settled-undrawn");
    let at = crate::app::targets::beside_env(&ctx, METRICS_RENDERER).unwrap_or_default();
    assert!(std::fs::write(at, "{").is_ok());

    let keys = Settled::replaced(&ctx, RENDERER_ADAPTER).await.keys;

    assert!(
        matches!(keys.as_slice(), [one] if one.became == Became::Untold
            && one.why.as_ref().is_some_and(|why| why.contains(METRICS_RENDERER))),
        "{keys:?}"
    );
}

/// A key file that leads elsewhere is not read.
#[cfg(unix)]
#[tokio::test]
async fn a_key_file_that_is_a_link_is_untold_and_not_followed() {
    let ctx = machine("settled-linked");
    let key = minted(&ctx, TELLING).unwrap_or_default();
    let held = crate::app::project::directory(&ctx).unwrap_or_default();
    let elsewhere = held.join("elsewhere");
    assert!(std::fs::write(&elsewhere, &key).is_ok());
    let at = held.join("config").join(TELLING).join(EVENTS_KEY_FILE);
    assert!(std::os::unix::fs::symlink(&elsewhere, at).is_ok());

    assert_eq!(
        said(&ctx, TELLING).await,
        [(TELLING.to_owned(), Opens::Events, Became::Untold)]
    );
}

/// Which services lost a key is said even where what gives them another does not read.
#[tokio::test]
async fn services_whose_keys_were_dropped_are_named_where_the_plugins_do_not_read() {
    let ctx = machine("settled-dropped-unread");
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(std::fs::write(at.unwrap_or_default(), "{").is_ok());

    let settled =
        Settled::dropped(&ctx, vec![(TELLING.to_owned(), Opens::Events)], Vec::new()).await;

    assert!(settled.keys.is_empty());
    assert!(settled.unread.is_some_and(|why| why.contains(TELLING)));
}
