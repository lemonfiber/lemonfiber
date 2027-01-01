//! When a value an install recipe asks for is asked: before the stack is held, and only for an
//! act nothing else refuses.

use std::sync::Arc;

use lemonfiber_fixtures::support::{Recording, spoke};

use super::super::{PROVING, installing, next, on, plugins, proving, record_of, source, updating};
use super::{claiming, installed_with, reciped, with_recipe};
use crate::app::Ctx;
use crate::app::engine::{LOCKFILE, claimed, released};
use crate::app::plugins::Consent;
use crate::error::codes::plugin::PLUGIN_OFFER_MOVED;
use crate::ports::asking::Asking as _;
use crate::test_support::Typing;

/// A stack whose claim recipe answers, and whoever is at its keyboard, looking at each question
/// whether a run holds the stack.
fn watched(name: &str) -> (Ctx, Arc<Typing>) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving(name, runner, claiming(200, r#"{"token":"t"}"#));
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let looking = Typing::looking_for(&env.with_file_name(LOCKFILE), "1234");
    (ctx.with_asking(looking.clone()), looking)
}

/// Whoever types a value an install asks for keeps no other act waiting meanwhile.
#[tokio::test]
async fn an_install_asks_before_it_holds_the_stack() {
    let (ctx, looking) = watched("ahead-install");
    let other = claimed(&ctx, "test").await;
    assert_eq!(looking.ask(""), "1234");
    if let Ok(claim) = other {
        released(claim).await;
    }
    assert!(installed_with(&ctx, "ahead-install", &[]).await.is_ok());
    assert_eq!(looking.seen(), [true, false]);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// An update asks as an install does.
#[tokio::test]
async fn an_update_asks_before_it_holds_the_stack() {
    let (ctx, looking) = watched("ahead-update");
    let first = source("ahead-update", PROVING);
    assert!(installing(&ctx, &first).await.is_ok());
    let newer = source("ahead-update-next", &with_recipe(&next()));
    assert!(updating(&ctx, &newer).await.is_ok());
    assert_eq!(looking.seen(), [false]);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
}

/// Nobody types a secret for an act that is refused anyway.
#[tokio::test]
async fn a_yes_to_another_reading_is_refused_before_anything_is_asked() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let typing = Typing::answering("1234");
    let ctx = proving("ahead-moved", runner, claiming(200, "{}")).with_asking(typing.clone());
    let plugin = source("ahead-moved", &reciped());
    let consent = Consent {
        agreement: Some("another".to_owned()),
        ..Consent::default()
    };
    let from = crate::plugin::Source::Path(plugin.to_path_buf());
    let refused = plugins(&ctx, &super::super::install(from, consent))
        .await
        .err();
    assert_eq!(refused.map(|one| one.code), Some(PLUGIN_OFFER_MOVED));
    assert!(typing.asked().is_empty());
    assert!(!record_of(&ctx).exists());
}
