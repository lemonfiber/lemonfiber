use super::reveal;
use crate::app::targets::record_secret;
use crate::config::Settings;
use crate::credential::{Held, Origin, State, REVEALED, SHOULDER};
use crate::test_support::a_context;

/// Reached through no filler: the lines these tests name are none a filler holds.
fn nowhere() -> &'static crate::wiring::Fillers {
    &EMPTY
}

static EMPTY: std::sync::LazyLock<crate::wiring::Fillers> =
    std::sync::LazyLock::new(crate::wiring::Fillers::default);

/// An inventory line naming a credential recorded under a test's own setting.
fn line(setting: &str) -> Held {
    Held {
        name: "qBittorrent web UI password".to_owned(),
        setting: setting.to_owned(),
        consumers: vec!["qBittorrent".to_owned()],
        location: "the settings file".to_owned(),
        origin: Origin::Lemonfiber,
        from: crate::origin::Origin::Bundled,
        state: State::Active,
        fingerprint: None,
        advisory: None,
    }
}

/// A run whose settings file is a scratch path unique to the named test, so
/// concurrent tests do not share one.
fn keeping(name: &str) -> crate::app::Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("reveal-{name}"));
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    a_context()
        .holding(dir_scratch)
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            ..Settings::default()
        })
        .build()
}

/// A value built rather than written, so nothing reads it as a real credential.
fn a_value() -> String {
    format!("{}{}", "the-", "recorded-value")
}

#[tokio::test]
async fn asking_once_prints_the_warning_and_not_the_value() {
    let ctx = keeping("once");
    let secret = a_value();
    let _ = record_secret(
        &ctx,
        "A_TEST_PASSWORD",
        &secret,
        crate::app::credentials::OPERATION,
    );

    let revealed = reveal(&ctx, &line("A_TEST_PASSWORD"), false, nowhere()).await;

    assert_eq!(revealed.value, None);
    assert_eq!(revealed.warning, SHOULDER);
}

#[tokio::test]
async fn asking_again_prints_the_value_with_the_warning_still_beside_it() {
    let ctx = keeping("again");
    let secret = a_value();
    let _ = record_secret(
        &ctx,
        "A_TEST_PASSWORD",
        &secret,
        crate::app::credentials::OPERATION,
    );

    let revealed = reveal(&ctx, &line("A_TEST_PASSWORD"), true, nowhere()).await;

    assert_eq!(revealed.value.as_deref(), Some(secret.as_str()));
    assert_eq!(revealed.warning, REVEALED);
}

/// Even where a value happens to sit under the same name, because a plugin's
/// secret is not one lemonfiber has captured and anything found there is not it.
#[tokio::test]
async fn a_plugins_secret_says_nothing_holds_it_rather_than_showing_anything() {
    let ctx = keeping("plugin");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let _ = crate::config::store::set(&env, "comics/api_key", &a_value());
    let mut held = line("comics/api_key");
    held.from = crate::origin::Origin::Plugin {
        named: "comics".to_owned(),
    };

    let revealed = reveal(&ctx, &held, true, nowhere()).await;

    assert_eq!(revealed.value, None);
    assert!(
        revealed.warning.contains("the plugin comics's"),
        "{}",
        revealed.warning
    );
}

#[tokio::test]
async fn a_credential_with_nothing_recorded_says_so_rather_than_showing_an_empty_value() {
    let ctx = keeping("nothing");

    let revealed = reveal(&ctx, &line("NOTHING_RECORDED_PASS"), true, nowhere()).await;

    assert_eq!(revealed.value, None);
    assert!(
        revealed.warning.contains("NOTHING_RECORDED_PASS"),
        "{}",
        revealed.warning
    );
}

#[tokio::test]
async fn a_plugins_secret_the_store_holds_is_printed_and_one_it_does_not_is_not() {
    let ctx = keeping("plugin-held");
    let secret = a_value();
    let at = crate::settings::secrets_at(&ctx).unwrap_or_default();
    let keeping = [crate::settings::Keeping {
        name: "comics:token",
        value: &secret,
        from: crate::settings::Source::Recipe,
        at: 1,
    }];
    assert!(crate::settings::kept(
        &at,
        &keeping,
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(())
    )
    .is_ok());
    let plugin = |setting: &str, state: State| Held {
        name: "comics token".to_owned(),
        setting: setting.to_owned(),
        from: crate::origin::Origin::Plugin {
            named: "comics".to_owned(),
        },
        state,
        ..line(setting)
    };

    let held = reveal(
        &ctx,
        &plugin("comics:token", State::Active),
        true,
        nowhere(),
    )
    .await;
    let absent = reveal(
        &ctx,
        &plugin("comics:other", State::Absent),
        true,
        nowhere(),
    )
    .await;

    assert_eq!(held.value.as_deref(), Some(secret.as_str()));
    assert_eq!(held.warning, REVEALED);
    assert_eq!(absent.value, None);
    assert!(
        absent.warning.contains("nothing holds it yet"),
        "{}",
        absent.warning
    );
}

#[tokio::test]
async fn a_key_in_use_the_media_server_does_not_answer_with_is_not_called_unrecorded() {
    let ctx = keeping("unanswered");
    for setting in [
        super::super::declining::SETTING,
        super::super::gating::SETTING,
    ] {
        let mut one = line(setting);

        let in_use = reveal(&ctx, &one, true, nowhere()).await;
        one.state = State::Absent;
        let absent = reveal(&ctx, &one, true, nowhere()).await;

        assert_eq!((in_use.value, absent.value), (None, None));
        assert!(
            in_use.warning.contains("ask again once it answers"),
            "{}",
            in_use.warning
        );
        assert!(
            absent.warning.contains("nothing recorded under"),
            "{}",
            absent.warning
        );
    }
}
