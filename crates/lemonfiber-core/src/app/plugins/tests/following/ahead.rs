//! When a value an install recipe asks for is asked: before the stack is held, and only for an
//! act nothing else refuses.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::support::{spoke, Recording};

use super::super::{installing, next, on, plugins, proving, record_of, source, updating, PROVING};
use super::{claiming, installed_with, reciped, with_recipe};
use crate::app::engine::{claimed, released, LOCKFILE};
use crate::app::plugins::Consent;
use crate::app::Ctx;
use crate::error::codes::plugin::PLUGIN_OFFER_MOVED;
use crate::ports::asking::Asking;
use crate::test_support::Typing;

/// Somebody at a keyboard, noting at each question whether the stack is held.
struct Looking {
    /// Where a run that holds the stack says so.
    lock: PathBuf,
    /// Whether it was held, at each question in turn.
    held: Mutex<Vec<bool>>,
}

impl Looking {
    /// Somebody looking at the stack `ctx` runs.
    fn at(ctx: &Ctx) -> Arc<Self> {
        let env = ctx.settings.env_file.clone().unwrap_or_default();
        Arc::new(Self {
            lock: env.with_file_name(LOCKFILE),
            held: Mutex::new(Vec::new()),
        })
    }

    /// Whether the stack was held at each question asked.
    fn seen(&self) -> Vec<bool> {
        self.held
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }
}

impl Asking for Looking {
    fn present(&self) -> bool {
        true
    }

    fn ask(&self, question: &str) -> String {
        self.secret(question)
    }

    fn secret(&self, _question: &str) -> String {
        if let Ok(mut held) = self.held.lock() {
            held.push(self.lock.exists());
        }
        "1234".to_owned()
    }
}

/// A stack whose claim recipe answers, and whoever is at its keyboard.
fn watched(name: &str) -> (Ctx, Arc<Looking>) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving(name, runner, claiming(200, r#"{"token":"t"}"#));
    let looking = Looking::at(&ctx);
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
