use crate::app::Ctx;
use crate::config::paths::{SECRETS, SETTINGS};
use crate::config::store;
use crate::test_support::{a_context, env_without_password};

/// A machine whose environment file holds `lines`.
fn holding(name: &str, lines: &[(&str, &str)]) -> Ctx {
    let env = env_without_password(&format!("passed-over-{name}"));
    for (key, value) in lines {
        assert!(store::set(&env, key, value).is_ok());
    }
    a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
}

/// Record `value` for the VPN's countries in the settings store of `ctx`'s machine.
fn recorded(ctx: &Ctx, value: &str) {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let at = env.with_file_name(SETTINGS);
    assert!(
        crate::settings::store::recorded(&at, &[("gluetun:countries", Some(value))].into()).is_ok()
    );
}

/// What a run says of the settings in the environment file when it starts.
async fn said(ctx: &Ctx) -> Vec<String> {
    let heard = std::sync::Arc::new(lemonfiber_fixtures::heard::Heard::default());
    crate::settings::filing::everything(&ctx.clone().with_narrator(heard.clone())).await;
    heard
        .said()
        .into_iter()
        .filter(|line| line.contains("settings store alone"))
        .collect()
}

/// A setting written into the file is said to be out of force once for each value it is given,
/// with the command that sets it, whether or not the store holds another. The line stays.
#[tokio::test]
async fn a_setting_typed_into_the_file_is_told_of_once_for_each_value_and_stays() {
    for (tag, held) in [("another", Some("Belgium")), ("none", None)] {
        let ctx = holding(tag, &[("VPN_COUNTRIES", "Sweden"), ("TZ", "UTC")]);
        let env = ctx.settings.env_file.clone().unwrap_or_default();
        if let Some(held) = held {
            recorded(&ctx, held);
        }

        let first = said(&ctx).await;

        assert!(
            matches!(first.as_slice(), [one] if one.contains("VPN_COUNTRIES")
                && one.contains("lemonfiber settings set gluetun:countries=")),
            "{tag}: {first:?}"
        );
        assert!(said(&ctx).await.is_empty(), "{tag}: it is said once");
        assert!(first.iter().all(|line| !line.contains("Sweden")), "{tag}");
        let kept = std::fs::read_to_string(env.with_file_name(SETTINGS)).unwrap_or_default();
        assert!(kept.contains("VPN_COUNTRIES") && !kept.contains("Sweden"));
        assert!(store::set(&env, "VPN_COUNTRIES", "Norway").is_ok());
        assert_eq!(said(&ctx).await.len(), 1, "{tag}: another value is said");
        let file = store::read(&env).unwrap_or_default();
        assert_eq!(file.get("VPN_COUNTRIES"), Some("Norway"), "{tag}");

        assert!(store::unset(&env, "VPN_COUNTRIES").is_ok());
        assert!(said(&ctx).await.is_empty(), "{tag}: the line is gone");
        assert!(store::set(&env, "VPN_COUNTRIES", "Norway").is_ok());
        assert_eq!(said(&ctx).await.len(), 1, "{tag}: it was written again");
    }
}

/// A line that says what the store holds loses nobody anything, and an empty one sets nothing.
#[tokio::test]
async fn a_line_that_says_what_is_in_force_or_nothing_is_not_told_of() {
    let ctx = holding("equal", &[("VPN_COUNTRIES", "Belgium"), ("DOMAIN", "")]);
    recorded(&ctx, "Belgium");

    assert!(super::passed_over(&ctx).is_empty());
    assert!(said(&ctx).await.is_empty());
    assert!(super::passed_over(&a_context().build()).is_empty());
}

/// Where it cannot be noted that somebody was told, they are told again, and a rehearsal says it
/// and notes nothing.
#[tokio::test]
async fn what_cannot_be_noted_is_said_again() {
    let ctx = holding("unnoted", &[("VPN_COUNTRIES", "Sweden")]);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let rehearsal = ctx.clone().rehearsing();
    assert_eq!(said(&rehearsal).await.len(), 1);
    assert_eq!(said(&rehearsal).await.len(), 1);
    assert!(!env.with_file_name(SETTINGS).exists());

    assert!(std::fs::create_dir_all(env.with_file_name(SETTINGS)).is_ok());

    assert_eq!(said(&ctx).await.len(), 1);
    assert_eq!(said(&ctx).await.len(), 1);
}

/// A key written twice is one setting, which says what its last line does.
#[test]
fn a_setting_written_twice_is_named_once() {
    let ctx = holding("twice", &[]);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let lines = "VPN_COUNTRIES=Sweden\nVPN_COUNTRIES=Norway\n";
    assert!(std::fs::write(env, lines).is_ok());

    let values: Vec<String> = super::passed_over(&ctx)
        .into_iter()
        .map(|one| one.value)
        .collect();

    assert_eq!(values, ["Norway"]);
}

/// Where no fingerprint can be made of what the line says, it is said and not noted.
#[tokio::test]
async fn a_line_nothing_can_be_noted_of_is_said_again() {
    let ctx = holding("unkeyed", &[("VPN_COUNTRIES", "Sweden")]);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::create_dir_all(env.with_file_name(SECRETS)).is_ok());

    assert_eq!(said(&ctx).await.len(), 1);
    assert_eq!(said(&ctx).await.len(), 1);
    assert!(!env.with_file_name(SETTINGS).exists());
}
