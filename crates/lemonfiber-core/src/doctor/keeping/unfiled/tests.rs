use lemonfiber_fixtures::passwords::{a_password, another_password};

use super::{CHECK, UnfiledCheck};
use crate::app::Ctx;
use crate::config::paths::{JOURNAL, SECRETS};
use crate::config::store;
use crate::doctor::Check as _;
use crate::doctor::open_accounts::tests::{machine, said};

/// A machine whose settings file holds two credentials and a setting.
fn holding(tag: &str) -> Ctx {
    let ctx = machine(&format!("unfiled-{tag}"), None);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    for (key, value) in [
        ("USENET_PASS", a_password().as_str()),
        ("INDEXER_APIKEY", another_password().as_str()),
        ("TZ", "Europe/Amsterdam"),
    ] {
        assert!(store::set(&env, key, value).is_ok());
    }
    ctx
}

async fn every(ctx: &Ctx) -> Vec<(String, String)> {
    said(&UnfiledCheck::new(ctx.clone()).run().await)
}

/// A directory in the place of `ctx`'s file `name`, which nothing can be read from or kept in.
fn blocking(ctx: &Ctx, name: &str) {
    let at = ctx
        .settings
        .env_file
        .clone()
        .unwrap_or_default()
        .with_file_name(name);
    let _ = std::fs::remove_file(&at);
    assert!(std::fs::create_dir_all(at).is_ok());
}

async fn found(ctx: &Ctx) -> String {
    let said = every(ctx).await;
    assert_eq!(said.len(), 1);
    said.into_iter()
        .find(|(check, _)| check == CHECK)
        .map(|(_, words)| words)
        .unwrap_or_default()
}

/// What stayed behind is named by its settings alone, with what stood in the way and what to do.
#[tokio::test]
async fn a_credential_that_cannot_be_moved_is_named_with_why_and_never_its_value() {
    let ctx = holding("refused");
    blocking(&ctx, SECRETS);

    let words = found(&ctx).await;

    for said in ["CRED-11", "USENET_PASS", "INDEXER_APIKEY", SECRETS] {
        assert!(words.contains(said), "{said} is not said");
    }
    assert!(words.contains("USENET_PASS (the secret store cannot be read, so none is in force)"));
    let values = [a_password(), another_password()];
    assert!(!values.iter().any(|value| words.contains(value)));
    assert!(!words.contains("Europe/Amsterdam"));
}

/// What stays in the file is used from nowhere.
#[tokio::test]
async fn a_credential_that_cannot_be_moved_is_not_used_from_the_settings_file() {
    let ctx = holding("not-used");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let blocked = crate::test_support::blocking(&env.with_file_name(JOURNAL));

    let words = found(&ctx).await;

    let _ = std::fs::remove_dir_all(&blocked);
    assert!(words.contains("CRED-11"));
    for key in ["USENET_PASS", "INDEXER_APIKEY"] {
        assert!(words.contains(&format!("{key} (none is in force)")));
        assert!(crate::app::targets::recorded_secret(&ctx, key).is_none());
    }
}

/// One that can be moved is, and a rehearsal moves nothing and says it did not.
#[tokio::test]
async fn a_credential_that_can_be_moved_leaves_the_file_and_a_rehearsal_leaves_it() {
    let ctx = holding("moved");

    assert_eq!(found(&ctx.clone().rehearsing()).await, "skipped");
    assert_eq!(crate::settings::typed::left_in(&ctx).len(), 2);

    assert_eq!(found(&ctx).await, "pass");
    assert!(crate::settings::typed::left_in(&ctx).is_empty());
}

/// A settings file nobody can read is not said to hold none.
#[tokio::test]
async fn a_settings_file_that_cannot_be_read_leaves_it_unknown() {
    let ctx = holding("unreadable");
    blocking(&ctx, ".env");

    let words = found(&ctx).await;

    assert!(words.starts_with("unknown"));
}

/// A line that differs from what is stored is named by itself, with which one is in force and
/// the command that takes the new one, and with neither value, on every run.
#[tokio::test]
async fn a_line_that_differs_from_the_stored_credential_is_named_with_what_takes_it() {
    let ctx = holding("differs");
    assert_eq!(found(&ctx).await, "pass");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(store::set(&env, "USENET_PASS", &another_password()).is_ok());

    for ctx in [&ctx, &ctx, &ctx.clone().rehearsing()] {
        let every = every(ctx).await;

        assert_eq!(every.len(), 1);
        let (check, words) = every.into_iter().next().unwrap_or_default();
        assert_eq!(check, "credentials.unfiled.USENET_PASS");
        for said in [
            "CRED-11",
            "the stored one is in force",
            "lemonfiber config set USENET_PASS",
        ] {
            assert!(words.contains(said), "{said} is not said");
        }
        let values = [a_password(), another_password()];
        assert!(!values.iter().any(|value| words.contains(value)));
    }
}

/// One that waits to be moved is named beside one that differs, each under its own name.
#[tokio::test]
async fn a_line_that_differs_and_one_that_cannot_be_moved_are_both_named() {
    let ctx = holding("both");
    assert_eq!(found(&ctx).await, "pass");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(store::set(&env, "USENET_PASS", &another_password()).is_ok());
    assert!(store::set(&env, "SONARR_API_KEY", &a_password()).is_ok());
    let blocked = crate::test_support::blocking(&env.with_file_name(JOURNAL));

    let every = every(&ctx).await;

    let _ = std::fs::remove_dir_all(&blocked);
    let names: Vec<&str> = every.iter().map(|(check, _)| check.as_str()).collect();
    assert_eq!(names, ["credentials.unfiled.USENET_PASS", CHECK]);
    assert!(
        every
            .iter()
            .any(|(_, words)| words.contains("SONARR_API_KEY (none is in force)"))
    );
}
