//! What revokes device keys nobody revoked by name: the password, the trusted apps, and a settings file or a journal in the way.

use super::*;

#[tokio::test]
async fn a_changed_password_revokes_every_device_key_at_the_next_look() {
    let (ctx, _) = a_machine("password");
    registered(&ctx, "pixel").await;
    password(&ctx, &lemonfiber_fixtures::passwords::another_password());
    let Ok(listing) = list(&ctx).await else {
        unreachable!("the listing reads");
    };
    assert!(listing.keys.iter().all(|key| key.revoked.is_some()));
    assert!(journaled(&ctx).contains(&Kind::DeviceKeyRevoked {
        name: "pixel".to_owned()
    }));
    assert!(told(&ctx).iter().any(|said| said.contains("was revoked")));
}

#[tokio::test]
async fn setting_the_password_revokes_at_once_and_so_does_removing_it() {
    let (ctx, _) = a_machine("set");
    registered(&ctx, "pixel").await;
    password(&ctx, &lemonfiber_fixtures::passwords::another_password());
    assert!(swept(&ctx).await.is_ok());
    assert!(kept(&ctx).active("pixel").is_none());
    let (ctx, _) = a_machine("removed");
    registered(&ctx, "pixel").await;
    if let Some(path) = ctx.settings.admission.as_deref() {
        assert!(crate::admission::forget(path).is_ok());
    }
    assert!(swept(&ctx).await.is_ok());
    assert!(kept(&ctx).active("pixel").is_none());
}

#[tokio::test]
async fn removing_an_app_revokes_every_device_key_it_made_and_no_other() {
    let (ctx, _) = a_machine("apps");
    registered(&ctx, "pixel").await;
    let other: Vec<AppIdentity> = AppIdentity::read("ios:ABCDE12345.app.other")
        .into_iter()
        .collect();
    trusting(&ctx, &[other.clone(), vec![recorded_app(&ctx)]].concat());
    assert!(swept(&ctx).await.is_ok());
    assert!(kept(&ctx).active("pixel").is_some());
    trusting(&ctx, &other);
    assert!(standing(&ctx, "pixel").await.is_err());
    assert!(kept(&ctx).active("pixel").is_none());
    assert!(journaled(&ctx).contains(&Kind::DeviceKeyRevoked {
        name: "pixel".to_owned()
    }));
    assert!(
        told(&ctx)
            .iter()
            .any(|said| said.contains("The device key named pixel was revoked"))
    );
}

#[tokio::test]
async fn settings_that_cannot_be_read_revoke_nothing_and_leave_nothing_standing() {
    let (ctx, _) = a_machine("unreadable");
    registered(&ctx, "pixel").await;
    let settings =
        crate::app::targets::beside_env(&ctx, crate::config::paths::SETTINGS).unwrap_or_default();
    assert!(std::fs::write(&settings, "not a settings store").is_ok());
    assert!(standing(&ctx, "pixel").await.is_err());
    assert!(kept(&ctx).active("pixel").is_some());
    assert!(revoke(&ctx, "pixel").await.is_ok());
    assert!(kept(&ctx).active("pixel").is_none());
}

#[tokio::test]
async fn a_journal_that_cannot_be_written_still_leaves_every_revoke_made_and_told() {
    let (ctx, _) = a_machine("unjournaled");
    registered(&ctx, "pixel").await;
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    assert!(std::fs::remove_file(&journal).is_ok());
    assert!(std::fs::create_dir_all(&journal).is_ok());
    assert!(revoke(&ctx, "pixel").await.is_err());
    assert!(kept(&ctx).active("pixel").is_none());
    assert!(
        told(&ctx)
            .iter()
            .any(|said| said.contains("The device key named pixel was revoked"))
    );
}

#[tokio::test]
async fn a_sweep_whose_journal_cannot_be_written_revokes_every_stale_key_all_the_same() {
    let (ctx, _) = a_machine("unjournaled-sweep");
    registered(&ctx, "pixel").await;
    password(&ctx, &lemonfiber_fixtures::passwords::another_password());
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    assert!(std::fs::remove_file(&journal).is_ok());
    assert!(std::fs::create_dir_all(&journal).is_ok());
    assert!(standing(&ctx, "pixel").await.is_err());
    assert!(kept(&ctx).active("pixel").is_none());
}
