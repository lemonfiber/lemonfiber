use super::{moved_credential, note_owed, owed_secret, record_secret};
use crate::settings::Shown;
use crate::test_support::curators::TELEVISION;

/// A context whose environment file, secret store and record of what is installed are
/// under a scratch directory named `name`, the television curator moved into its plugin
/// and its key minted.
fn moved(name: &str) -> (crate::app::Ctx, std::path::PathBuf) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let env = scratch.join(".env");
    let ctx = crate::test_support::a_context()
        .holding(scratch)
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    TELEVISION.recorded(&ctx);
    TELEVISION.minted(&ctx, "minted-k3y");
    (ctx, env.with_file_name(crate::config::paths::PLUGINS))
}

/// The credential of a service a part moved in place of is the key minted for it that the
/// adapter in front of it is handed; none where the record of what is installed cannot be
/// read, and none where nothing the adapter is handed was minted for the service.
#[test]
fn a_moved_parts_credential_is_the_key_minted_for_its_service() {
    let (minted, _) = moved("moved-credential");
    let (unminted, record) = moved("moved-credential-unminted");
    let mut register = crate::plugin::Register::empty();
    let recorded = TELEVISION.installed().map(|mut installed| {
        for secret in &mut installed.declared.secrets {
            secret.minted = false;
        }
        register.record(installed)
    });
    let _ = std::fs::write(&record, register.to_json().unwrap_or_default());
    let (unread, record) = moved("moved-credential-unread");
    let _ = std::fs::write(&record, "{");

    assert!(recorded.is_some_and(|recorded| recorded.is_ok()));
    assert_eq!(
        moved_credential(&minted, "sonarr"),
        Some("minted-k3y".to_owned())
    );
    assert_eq!(moved_credential(&minted, "radarr"), None);
    assert_eq!(moved_credential(&unminted, "sonarr"), None);
    assert_eq!(moved_credential(&unread, "sonarr"), None);
}

/// The very value recorded again is still the one that was seen, so it is owed another still; a
/// new one is owed nothing.
#[test]
fn a_password_recorded_again_as_it_was_is_still_owed_another() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owed-again");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(project.join(".env")),
            ..crate::config::Settings::default()
        })
        .build();
    let key = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;
    let (seen, new) = (
        lemonfiber_fixtures::passwords::a_password(),
        lemonfiber_fixtures::passwords::another_password(),
    );
    assert!(record_secret(&ctx, key, &seen, "seed").is_ok());
    assert!(note_owed(&ctx, key, Shown::Refused).is_ok());

    for (value, owed) in [(&seen, Some(Shown::Owed)), (&new, None)] {
        let entered = crate::settings::Keeping {
            name: &crate::settings::legacy::held_as(key).unwrap_or_default(),
            value,
            from: crate::settings::Source::Operator,
            at: 2,
        };
        let at = crate::settings::secrets_at(&ctx).unwrap_or_default();
        let chance = lemonfiber_fixtures::ports::Chance::cycling();
        assert!(crate::settings::kept(&at, &[entered], &chance, &|_| Ok(())).is_ok());
        assert_eq!(owed_secret(&ctx, key), owed);
    }
}
