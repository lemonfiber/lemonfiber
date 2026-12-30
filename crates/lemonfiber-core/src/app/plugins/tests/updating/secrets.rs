//! An update and its undo over secrets that cannot be read, or that were replaced in between.

use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};

use super::super::{document, on};
use super::keeping::{held, kept, machine, made, root, updated, EARLIER, NEWER};
use super::undoing::{describing, holding_accounts, last, moved, older_while_closed, why};
use crate::app::putting_back::undo;
use crate::app::Ctx;
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::service::Member;
use crate::test_support::media;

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
/// undo says that nothing changed, names the file and says what to do with it.
#[tokio::test]
async fn a_store_that_cannot_be_read_leaves_the_version_installed_as_it_is() {
    let (ctx, runner) = unreadable(machine("secrets-update").await);
    assert!(updated(&ctx, "secrets-update").await.is_none());
    assert!(!runner.ran("rm") && !runner.ran("up"));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert!(kept(&ctx).is_empty());

    let ctx = moved("secrets-undo").await;
    let at = last(&ctx);
    assert!(at.is_some());
    let (ctx, runner) = unreadable(ctx);
    let refused = undo(&ctx, at).await.err();
    let secrets = crate::settings::secrets_at(&ctx).unwrap_or_default();
    assert!(
        refused.as_ref().is_some_and(|one| {
            let mut ways = one.remedies.iter();
            one.summary.contains(&secrets.display().to_string())
                && one.meaning.starts_with("Nothing has been changed")
                && ways.any(|way| {
                    way.action.starts_with("Make the file readable again")
                        && way.detail.as_deref() == Some("lemonfiber restore")
                })
        }),
        "{refused:?}"
    );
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

/// Everything an undo changes: the versions on record, the plugin's entry in the project, each
/// file its service wrote, what is kept of the version before, and the update to undo.
type Machine = (
    Vec<Installed>,
    String,
    [Option<String>; 3],
    Vec<String>,
    Option<crate::instant::Instant>,
);

/// `ctx`'s machine as an undo finds it.
fn standing(ctx: &Ctx) -> Machine {
    let read = |at: std::path::PathBuf| std::fs::read_to_string(at).ok();
    let files = [
        held(ctx),
        read(made(ctx).join("index")),
        read(root(ctx).join("komga/about.json")),
    ];
    let register = crate::app::plugins::read_or_empty(ctx);
    (
        register.installed().to_vec(),
        document(ctx),
        files,
        kept(ctx),
        last(ctx),
    )
}

/// Older data in which lemonfiber's own account does not open with the password held for it
/// turns the undo back: the machine is as it was, and what is said names the account, where
/// its password is set and what still leads to the earlier version.
#[tokio::test(start_paused = true)]
async fn older_data_that_does_not_open_to_lemonfiber_leaves_the_machine_as_it_was() {
    let (mut ctx, seen) = holding_accounts(moved("secrets-own").await);
    media::moved_in(&ctx);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Healthy)
            .alongside(media::running()),
    );
    let server = ctx.stack.manifest().ok();
    let server = server.and_then(|manifest| crate::app::targets::hosted(&ctx, &manifest));
    assert!(server.is_some_and(|server| server.record_password(&ctx, "held-now").is_ok()));
    let mut ada = media::member("a7f3", "Ada", true);
    ada.access.administrator = true;
    let now = media::household(std::slice::from_ref(&ada), &ada, &[]);
    let older = Fake::by_path_in_turn(vec![
        (media::identity("household"), vec![media::refusing()]),
        (
            media::identity("whoever"),
            vec![media::answered(&None::<Member>)],
        ),
    ]);
    let http = older_while_closed(&seen, Fake::by_path_in_turn(now), older);
    let ctx = ctx.with_http(http.clone());
    let before = standing(&ctx);
    let [data, further, about] = &before.2;
    assert_eq!(data.as_deref(), Some(NEWER));
    assert_eq!(further.as_deref(), Some(NEWER));
    assert!(about.is_some());

    let refused = undo(&ctx, last(&ctx)).await.err();

    assert_eq!(standing(&ctx), before);
    let next = refused.as_ref().is_some_and(|one| {
        let mut ways = one.remedies.iter();
        ways.any(|way| way.action.contains("lemonfiber plugin update komga"))
    });
    let said = why(refused);
    assert!(next, "{said}");
    for told in [
        "komga 1.3.0 is on again, with its data",
        "the account admin, which lemonfiber signs in to komga with",
        "The password of admin is set in komga itself",
    ] {
        assert!(said.contains(told), "{said}");
    }
    let sent = http.requests();
    assert!(media::asked(&sent, "suspend").is_empty() && media::asked(&sent, "claim").is_empty());
}
