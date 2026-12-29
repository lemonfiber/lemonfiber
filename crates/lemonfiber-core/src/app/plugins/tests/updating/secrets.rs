//! An update and its undo over secrets that cannot be read, or that were replaced in between.

use std::sync::Arc;

use lemonfiber_fixtures::support::{spoke, Recording};

use super::super::on;
use super::keeping::{held, kept, machine, updated, EARLIER, NEWER};
use super::undoing::{describing, last, moved, why};
use crate::app::putting_back::undo;
use crate::app::Ctx;

/// `ctx` whose secret store cannot be read, with what was asked of its engine.
fn unreadable(mut ctx: Ctx) -> (Ctx, Arc<Recording>) {
    let secrets = crate::settings::secrets_at(&ctx).unwrap_or_default();
    let _ = std::fs::remove_file(&secrets);
    assert!(std::fs::create_dir(&secrets).is_ok());
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();
    (ctx, runner)
}

/// Neither an update nor an undo stops anything where the secret store cannot be read, and the
/// undo names the version that still runs.
#[tokio::test]
async fn a_store_that_cannot_be_read_leaves_the_version_installed_as_it_is() {
    let (ctx, runner) = unreadable(machine("secrets-update").await);
    assert!(updated(&ctx, "secrets-update").await.is_none());
    assert!(!runner.ran("rm") && !runner.ran("up"));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert!(kept(&ctx).is_empty());

    let (ctx, runner) = unreadable(moved("secrets-undo").await);
    let said = why(undo(&ctx, last(&ctx)).await.err());
    assert!(said.contains("komga still runs 1.3.0"), "{said}");
    assert!(said.contains("Nothing was changed"), "{said}");
    assert!(!runner.ran("rm") && !runner.ran("up"));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}

/// A password no plugin declares, replaced after the update, is one the older data does not
/// hold: the undo names it with nothing changed, and goes through once that is undone.
#[tokio::test]
async fn a_password_replaced_since_the_update_is_put_back_before_the_undo() {
    let ctx = moved("secrets-password").await;
    let key = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;
    let held_then = |password: serde_json::Value| {
        describing(&ctx, |aside| {
            if let Some(credentials) = aside.pointer_mut("/credentials") {
                *credentials = password;
            }
        });
    };

    held_then(serde_json::json!({ key: "older" }));
    let said = why(undo(&ctx, last(&ctx)).await.err());
    assert!(
        said.contains(key) && said.contains("was replaced after the update"),
        "{said}"
    );
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));

    held_then(serde_json::json!({}));
    assert!(undo(&ctx, last(&ctx)).await.is_ok());
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}
