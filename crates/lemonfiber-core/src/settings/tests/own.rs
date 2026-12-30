use crate::settings::own::{
    is_configs, is_core, refusal, Unset, BACKUP_LIMIT, CLEANUP, CLEANUP_HELD, CLEANUP_ON,
    CODES_BY_ADDRESS, CODES_PERIOD, CODES_PER_PERIOD, CODES_WAITING, COPY_STALLED,
    DASHBOARD_SEARCH, DEFAULT_DOMAIN, DEFAULT_SEARCH, DEVICE_KEY_APPS, DEVICE_KEY_AUTHENTICATORS,
    DOMAIN, GUIDE_HOURS,
};

fn fingerprint() -> String {
    "0f".repeat(32)
}

#[test]
fn the_core_settings_are_a_closed_list_and_every_other_own_key_is_configs() {
    assert!(is_core(DEVICE_KEY_APPS));
    assert!(!is_configs(DEVICE_KEY_APPS));
    assert!(is_configs("LEMONFIBER_IDEMPOTENCY_MINUTES"));
    assert!(!is_core("LEMONFIBER_IDEMPOTENCY_MINUTES"));
    assert!(!is_configs("VPN_COUNTRIES"));
    assert!(!is_core("gluetun:countries"));
}

#[test]
fn what_a_core_setting_holds_unset_is_written_as_its_value_would_be() {
    assert_eq!(Unset::Text("off").written().as_deref(), Some("off"));
    assert_eq!(Unset::Number(12).written().as_deref(), Some("12"));
    assert_eq!(Unset::Switch(true).written().as_deref(), Some("on"));
    assert_eq!(Unset::Switch(false).written().as_deref(), Some("off"));
    assert_eq!(Unset::Nothing.written(), None);
}

#[test]
fn an_identity_in_either_form_is_taken() {
    for value in [
        format!("android:app.example.lemon@{}", fingerprint()),
        format!("android:a.b_c@{}", fingerprint().to_uppercase()),
        "ios:ABCDE12345.app.example.lemon".to_owned(),
        format!(
            "android:app.example.lemon@{}, ios:ABCDE12345.app-example",
            fingerprint()
        ),
    ] {
        assert_eq!(refusal(DEVICE_KEY_APPS, &value), None, "{value}");
    }
}

#[test]
fn an_identity_in_neither_form_is_refused_naming_it() {
    for wrong in [
        "android:app@0f".to_owned(),
        format!("android:app@{}", fingerprint()),
        format!("android:1app.example@{}", fingerprint()),
        format!("android:app.example@{}", "0g".repeat(32)),
        format!("android:app.example{}", fingerprint()),
        "ios:abcde12345.app".to_owned(),
        "ios:ABCDE1234.app".to_owned(),
        "ios:ABCDE12345.".to_owned(),
        "ios:ABCDE12345.app/x".to_owned(),
        "windows:anything".to_owned(),
    ] {
        let said = refusal(DEVICE_KEY_APPS, &format!("ios:ABCDE12345.ok,{wrong}"));
        assert!(
            said.as_deref()
                .is_some_and(|said| said.contains(&wrong) && !said.contains("ios:ABCDE12345.ok,")),
            "{wrong}: {said:?}"
        );
    }
    assert!(refusal(DEVICE_KEY_APPS, "ios:ABCDE12345.ok,")
        .is_some_and(|said| said.contains("an empty entry")));
    assert_eq!(refusal("gluetun:countries", "windows:anything"), None);
}

#[test]
fn an_authenticator_model_is_taken_by_its_aaguid_and_anything_else_refused_naming_it() {
    assert!(is_core(DEVICE_KEY_AUTHENTICATORS));
    let model = "ee882879-721c-4913-9775-3dfcce97072a";
    assert_eq!(refusal(DEVICE_KEY_AUTHENTICATORS, model), None);
    assert_eq!(
        refusal(
            DEVICE_KEY_AUTHENTICATORS,
            &format!("{model}, {}", model.to_uppercase())
        ),
        None
    );
    let said = refusal(DEVICE_KEY_AUTHENTICATORS, &format!("{model},yubikey"));
    assert!(
        said.as_deref()
            .is_some_and(|said| said.contains("yubikey") && !said.contains(model)),
        "{said:?}"
    );
}

#[test]
fn the_dashboards_search_address_is_a_core_setting() {
    assert!(is_core(DASHBOARD_SEARCH));
    assert!(!is_configs(DASHBOARD_SEARCH));
}

#[test]
fn an_absolute_web_address_is_taken_for_the_dashboards_search() {
    for value in [
        DEFAULT_SEARCH,
        "https://www.ecosia.org/search?q=",
        "http://search.home.arpa/?q=",
    ] {
        assert_eq!(refusal(DASHBOARD_SEARCH, value), None, "{value}");
    }
}

#[test]
fn anything_but_an_absolute_web_address_is_refused_naming_the_setting() {
    for value in [
        "",
        "duckduckgo.com/?q=",
        "/search?q=",
        "ftp://example.com/?q=",
        "javascript:alert(1)",
        "https:///?q=",
        "https://example.com/?q= more",
    ] {
        assert!(
            refusal(DASHBOARD_SEARCH, value).is_some_and(|said| said.starts_with(DASHBOARD_SEARCH)),
            "{value:?}"
        );
    }
}

#[test]
fn the_dashboards_search_address_is_the_one_recorded_or_the_default_and_a_bad_one_is_refused() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("dashboard-search");
    let env = scratch.path().join(".env");
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let record = |value: &str| {
        crate::settings::store::recorded(&settings, &[(DASHBOARD_SEARCH, Some(value))].into())
            .is_ok()
    };

    assert_eq!(
        crate::settings::dashboard_search(&ctx),
        Ok(DEFAULT_SEARCH.to_owned())
    );
    assert!(record("https://www.ecosia.org/search?q="));
    assert_eq!(
        crate::settings::dashboard_search(&ctx),
        Ok("https://www.ecosia.org/search?q=".to_owned())
    );
    assert!(record("ecosia.org/search?q="));
    assert!(crate::settings::dashboard_search(&ctx)
        .is_err_and(|said| said.starts_with(DASHBOARD_SEARCH)));
}

#[test]
fn the_guide_window_is_a_core_setting_taking_a_whole_number_of_hours_up_to_a_week() {
    assert!(is_core(GUIDE_HOURS));
    assert!(!is_configs(GUIDE_HOURS));
    for value in ["1", "12", "168"] {
        assert_eq!(refusal(GUIDE_HOURS, value), None, "{value}");
    }
    for value in ["", "0", "169", "-1", "12.5", "twelve", " 12"] {
        assert!(
            refusal(GUIDE_HOURS, value).is_some_and(|said| said.starts_with(GUIDE_HOURS)),
            "{value:?}"
        );
    }
}

#[test]
fn library_cleanup_is_on_or_held_and_nothing_else() {
    assert!(is_core(CLEANUP));
    for value in [CLEANUP_ON, CLEANUP_HELD] {
        assert_eq!(refusal(CLEANUP, value), None, "{value}");
    }
    for value in ["", "off", "Held", "true"] {
        assert_eq!(
            refusal(CLEANUP, value),
            Some(format!(
                "{CLEANUP} is {CLEANUP_ON} or {CLEANUP_HELD}, and {value} is neither"
            )),
            "{value:?}"
        );
    }
}

#[test]
fn the_guide_window_is_the_one_recorded_or_twelve_hours_where_none_or_no_number_is() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("guide-hours");
    let env = scratch.path().join(".env");
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let record = |value: &str| {
        crate::settings::store::recorded(&settings, &[(GUIDE_HOURS, Some(value))].into()).is_ok()
    };

    assert_eq!(crate::settings::guide_hours(&ctx), 12);
    assert!(record("48"));
    assert_eq!(crate::settings::guide_hours(&ctx), 48);
    assert!(record("a fortnight"));
    assert_eq!(crate::settings::guide_hours(&ctx), 12);
}

#[test]
fn a_domain_is_taken_and_anything_a_name_cannot_be_put_in_front_of_is_refused() {
    assert!(is_core(DOMAIN));
    for value in ["home.lan", "nas", "my-home.example.org"] {
        assert_eq!(refusal(DOMAIN, value), None, "{value}");
    }
    let long = "a".repeat(64);
    let longest = ["a"; 128].join(".");
    for value in [
        "",
        "home..example",
        "-home.example",
        "home-.example",
        "home example",
        "https://home.example",
        long.as_str(),
        longest.as_str(),
    ] {
        assert!(
            refusal(DOMAIN, value).is_some_and(|said| said.contains(DOMAIN)),
            "{value}"
        );
    }
}

#[test]
fn a_domain_no_network_resolves_is_refused_naming_why() {
    for value in ["house.test", "example", "my.INVALID", "nas.localhost"] {
        assert!(
            refusal(DOMAIN, value).is_some_and(|said| said.contains(value)
                && said.contains("example, test, invalid and localhost")),
            "{value}"
        );
    }
    for value in ["home.local", "home.lan", "test.house.net"] {
        assert_eq!(refusal(DOMAIN, value), None, "{value}");
    }
}

#[test]
fn the_household_domain_is_the_one_recorded_or_the_default_where_none_or_no_domain_is() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("household-domain");
    let env = scratch.path().join(".env");
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let record = |value: &str| {
        crate::settings::store::recorded(&settings, &[(DOMAIN, Some(value))].into()).is_ok()
    };

    assert_eq!(crate::settings::household_domain(&ctx), DEFAULT_DOMAIN);
    assert!(record(" home.example "));
    assert_eq!(crate::settings::household_domain(&ctx), "home.example");
    assert!(record("home..example"));
    assert_eq!(crate::settings::household_domain(&ctx), DEFAULT_DOMAIN);
}

#[tokio::test]
async fn changing_the_dashboards_search_address_applies_the_dashboard_again() {
    use crate::test_support::{contracted, CONTRACTED_KEY, CONTRACTED_PORT};
    use lemonfiber_fixtures::http::{Answer, Fake};

    const SHOWER: &str = "shower";
    const APPLY: &str = "/lemonfiber/dashboard.show/v1/apply";
    let machine = super::changing::machine(
        "dashboard-search",
        super::changing::running(&[SHOWER]).publishing(&[(SHOWER, "127.0.0.1", CONTRACTED_PORT)]),
    );
    let project = crate::app::targets::project_directory(
        &machine.ctx.stack,
        machine.ctx.settings.stack_dir.as_deref(),
    )
    .unwrap_or_default();
    let key = crate::plugin::key_file(&project, SHOWER);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&project));
    let _ = std::fs::write(&key, CONTRACTED_KEY);
    let env = machine.ctx.settings.env_file.clone().unwrap_or_default();
    assert!(
        crate::config::store::set(&env, crate::wiring::FILLS_KEY, "dashboard.show=shower").is_ok()
    );
    let mut register = crate::app::plugins::read(&machine.ctx)
        .unwrap_or_else(|_| crate::plugin::Register::empty());
    assert!(register
        .record(contracted(SHOWER, SHOWER, "dashboard.show"))
        .is_ok());
    let kept = crate::app::targets::beside_env(&machine.ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let http = Fake::by_path_in_turn(vec![
        (
            "/lemonfiber/dashboard.show/v1/panels",
            vec![Answer::reply(200, r#"{"groups":[],"widgets":[]}"#)],
        ),
        (APPLY, vec![Answer::reply(204, "")]),
    ]);
    let ctx = machine.ctx.clone().with_http(http.clone());
    let search = "https://www.ecosia.org/search?q=";

    let set =
        super::changing::agreed(&ctx, crate::settings::own::DASHBOARD_SEARCH, Some(search)).await;

    assert!(set.is_ok(), "{set:?}");
    let told: Vec<String> = http
        .requests()
        .into_iter()
        .filter(|one| one.url.ends_with(APPLY))
        .filter_map(|one| one.body)
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told.iter().all(|body| body.contains(search)), "{told:?}");
}

#[test]
fn the_sign_in_code_limits_are_core_settings_each_held_to_its_range_or_on_and_off() {
    for (name, taken, refused) in [
        (CODES_WAITING, ["1", "3", "100"], ["0", "101", ""]),
        (CODES_PER_PERIOD, ["1", "10", "1000"], ["0", "1001", ""]),
        (CODES_PERIOD, ["1", "15", "1440"], ["0", "1441", ""]),
        (
            CODES_BY_ADDRESS,
            ["on", "off", "yes"],
            ["maybe", "sure", "2"],
        ),
    ] {
        assert!(is_core(name));
        assert!(!is_configs(name));
        for value in taken {
            assert_eq!(refusal(name, value), None, "{name}={value}");
        }
        for value in refused.into_iter().chain(["three"]) {
            assert!(
                refusal(name, value).is_some_and(|said| said.starts_with(name)),
                "{name}={value:?}"
            );
        }
    }
}

#[test]
fn the_sign_in_code_limits_are_those_recorded_or_their_defaults_where_none_or_no_value_is() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("sign-in-codes");
    let env = scratch.path().join(".env");
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let record = |values: &[(&str, &str)]| {
        let changing = values
            .iter()
            .map(|(name, value)| (*name, Some(*value)))
            .collect();
        crate::settings::store::recorded(&settings, &changing).is_ok()
    };
    let defaults = crate::sign_in_codes::Limits {
        waiting: 3,
        per_period: 10,
        period: std::time::Duration::from_secs(15 * 60),
        by_address: false,
    };

    assert_eq!(crate::settings::sign_in_codes(&ctx), defaults);
    assert!(record(&[
        (CODES_WAITING, "5"),
        (CODES_PER_PERIOD, "20"),
        (CODES_PERIOD, "60"),
        (CODES_BY_ADDRESS, "on"),
    ]));
    assert_eq!(
        crate::settings::sign_in_codes(&ctx),
        crate::sign_in_codes::Limits {
            waiting: 5,
            per_period: 20,
            period: std::time::Duration::from_secs(60 * 60),
            by_address: true,
        }
    );
    assert!(record(&[
        (CODES_WAITING, "many"),
        (CODES_PER_PERIOD, "0"),
        (CODES_PERIOD, "a day"),
        (CODES_BY_ADDRESS, "maybe"),
    ]));
    assert_eq!(crate::settings::sign_in_codes(&ctx), defaults);
}

#[test]
fn the_house_s_locale_is_a_core_setting_taking_a_language_region_tag() {
    use crate::settings::own::LOCALE;
    assert!(is_core(LOCALE));
    assert_eq!(refusal(LOCALE, "nl-NL"), None);
    assert!(refusal(LOCALE, "nl_NL.UTF-8").is_some_and(
        |said| said.starts_with(LOCALE) && said.contains("language and region as one tag")
    ));
}

#[test]
fn the_zone_and_the_locale_are_published_from_what_holds_them_and_not_written_as_themselves() {
    use lemonfiber_manifest::container::{DOMAIN as PUBLISHED_DOMAIN, LOCALE, TIMEZONE};
    assert_eq!(
        crate::settings::published_from(TIMEZONE),
        Some(crate::config::ZONE_KEY)
    );
    assert_eq!(
        crate::settings::published_from(LOCALE),
        Some(crate::settings::own::LOCALE)
    );
    assert_eq!(crate::settings::published_from(PUBLISHED_DOMAIN), None);
    assert!(crate::settings::is_stored(PUBLISHED_DOMAIN));
    assert!(!crate::settings::is_stored(TIMEZONE));
    assert!(!crate::settings::is_stored(LOCALE));
    for (name, command) in [
        (TIMEZONE, "lemonfiber config set TZ <value>"),
        (LOCALE, "lemonfiber settings set LEMONFIBER_LOCALE=<value>"),
    ] {
        for read in [true, false] {
            let refused = crate::settings::fences::settings_takes(name, read).err();
            assert_eq!(
                refused.as_ref().map(|problem| problem.code),
                Some(crate::error::codes::setting::TAKEN_ELSEWHERE),
                "{name}"
            );
            assert!(
                refused.is_some_and(|problem| format!("{problem:?}").contains(command)),
                "{name}"
            );
        }
    }
}

/// A name the other command writes is answered with that command as it is typed.
#[test]
fn a_name_the_other_command_writes_is_answered_with_a_line_that_runs() {
    use crate::settings::fences::{config_takes, settings_takes};
    let configs = "LEMONFIBER_ANYTHING";
    for (refused, line) in [
        (
            config_takes(crate::config::DOMAIN_KEY, true),
            "lemonfiber settings set domain=<value>".to_owned(),
        ),
        (
            settings_takes(configs, false),
            format!("lemonfiber config set {configs} <value>"),
        ),
    ] {
        let remedies = refused.err().map(|problem| problem.remedies.clone());
        assert!(
            remedies
                .iter()
                .flatten()
                .any(|one| one.detail.as_deref() == Some(line.as_str())),
            "{line}: {remedies:?}"
        );
    }
}

#[test]
fn the_backup_limit_and_the_stall_are_those_recorded_and_a_bad_one_is_refused() {
    use crate::instant::MINUTE;
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("copying-settings");
    let env = scratch.path().join(".env");
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let record = |name: &str, value: &str| {
        crate::settings::store::recorded(&settings, &[(name, Some(value))].into()).is_ok()
    };

    assert_eq!(crate::settings::backup_limit(&ctx), None);
    assert_eq!(crate::settings::copy_stalled(&ctx), 5 * MINUTE);
    assert!(record(BACKUP_LIMIT, "50"));
    assert!(record(COPY_STALLED.0, "9"));
    assert_eq!(crate::settings::backup_limit(&ctx), Some(50 << 20));
    assert_eq!(crate::settings::copy_stalled(&ctx), 9 * MINUTE);

    assert!(refusal(BACKUP_LIMIT, "fast").is_some());
    assert_eq!(refusal(BACKUP_LIMIT, "off"), None);
    assert!(refusal(COPY_STALLED.0, "0").is_some());
    assert_eq!(refusal(COPY_STALLED.0, "1440"), None);
}

#[test]
fn the_subtitle_languages_are_iso_639_1_codes_each_named_once_and_anything_else_is_refused() {
    use crate::settings::own::{subtitle_languages, SUBTITLE_LANGUAGES};

    assert!(is_core(SUBTITLE_LANGUAGES));
    assert_eq!(
        crate::settings::own::unset(SUBTITLE_LANGUAGES),
        Some(Unset::Nothing)
    );
    assert_eq!(
        subtitle_languages("nl, en,de"),
        Ok(vec!["nl".to_owned(), "en".to_owned(), "de".to_owned()])
    );
    assert_eq!(refusal(SUBTITLE_LANGUAGES, "en"), None);
    for wrong in ["eng", "EN", "xx", "en,,nl", "en,en", ""] {
        assert!(refusal(SUBTITLE_LANGUAGES, wrong)
            .is_some_and(|why| why.starts_with(SUBTITLE_LANGUAGES)));
    }
    assert!(refusal(SUBTITLE_LANGUAGES, "en,eng,")
        .is_some_and(|why| why.ends_with("eng, an empty entry is not one")));
}

#[test]
fn the_subtitle_providers_are_names_each_given_once_and_an_empty_or_repeated_one_is_refused() {
    use crate::settings::own::{subtitle_providers, SUBTITLE_PROVIDERS};

    assert!(is_core(SUBTITLE_PROVIDERS));
    assert_eq!(
        subtitle_providers("opensubtitlescom, addic7ed"),
        Ok(vec!["opensubtitlescom".to_owned(), "addic7ed".to_owned()])
    );
    assert_eq!(refusal(SUBTITLE_PROVIDERS, "addic7ed"), None);
    for wrong in ["", "addic7ed,,", "addic7ed,addic7ed"] {
        assert!(refusal(SUBTITLE_PROVIDERS, wrong)
            .is_some_and(|why| why.starts_with(SUBTITLE_PROVIDERS)));
    }
}

#[test]
fn the_subtitle_settings_are_those_recorded_or_none_where_none_or_no_list_is() {
    use crate::settings::own::{SUBTITLE_LANGUAGES, SUBTITLE_PROVIDERS};

    let scratch = lemonfiber_fixtures::scratch::Scratch::new("subtitle-settings");
    let env = scratch.path().join(".env");
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    let settings = env.with_file_name(crate::config::paths::SETTINGS);
    let record = |name: &str, value: &str| {
        crate::settings::store::recorded(&settings, &[(name, Some(value))].into()).is_ok()
    };

    assert!(crate::settings::subtitle_languages(&ctx).codes.is_empty());
    assert!(crate::settings::subtitle_providers(&ctx).is_empty());
    assert!(record(SUBTITLE_LANGUAGES, "nl,en"));
    assert!(record(SUBTITLE_PROVIDERS, "addic7ed"));
    assert_eq!(
        crate::settings::subtitle_languages(&ctx).codes,
        ["nl", "en"]
    );
    assert_eq!(crate::settings::subtitle_providers(&ctx), ["addic7ed"]);
    assert!(record(SUBTITLE_LANGUAGES, "dutch"));
    assert!(record(SUBTITLE_PROVIDERS, ","));
    assert!(crate::settings::subtitle_languages(&ctx).codes.is_empty());
    assert!(crate::settings::subtitle_providers(&ctx).is_empty());
}

#[test]
fn the_subtitle_settle_is_an_hour_until_minutes_are_recorded_and_nonsense_is_refused() {
    use crate::instant::MINUTE;
    use crate::settings::own::SUBTITLE_SETTLE;
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("subtitle-settle-settings");
    let env = scratch.path().join(".env");
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            ..crate::config::Settings::default()
        })
        .build();
    let settings = env.with_file_name(crate::config::paths::SETTINGS);

    assert_eq!(crate::settings::subtitle_settle(&ctx), 60 * MINUTE);
    assert!(
        crate::settings::store::recorded(&settings, &[(SUBTITLE_SETTLE.0, Some("90"))].into())
            .is_ok()
    );
    assert_eq!(crate::settings::subtitle_settle(&ctx), 90 * MINUTE);

    for nonsense in ["14", "10081", "0", "-5", "an hour", ""] {
        let refused = refusal(SUBTITLE_SETTLE.0, nonsense);
        assert!(
            refused
                .as_deref()
                .is_some_and(|why| why.starts_with("LEMONFIBER_SUBTITLE_SETTLE_MINUTES is ")),
            "{nonsense}: {refused:?}"
        );
    }
    for sane in ["15", "60", "10080"] {
        assert_eq!(refusal(SUBTITLE_SETTLE.0, sane), None, "{sane}");
    }
}

#[test]
fn the_usenet_connections_are_a_core_setting_from_one_to_five_hundred() {
    use crate::settings::own::USENET_CONNECTIONS;

    assert!(is_core(USENET_CONNECTIONS.0));
    for nonsense in ["0", "501", "eight", ""] {
        let refused = refusal(USENET_CONNECTIONS.0, nonsense);
        assert!(
            refused
                .as_deref()
                .is_some_and(|why| why.starts_with("LEMONFIBER_USENET_CONNECTIONS is ")),
            "{nonsense}: {refused:?}"
        );
    }
    for sane in ["1", "8", "500"] {
        assert_eq!(refusal(USENET_CONNECTIONS.0, sane), None, "{sane}");
    }
}

/// What is published of each setting is what a value given for it is held to: every word and
/// both ends of the numbers are taken, and a number past either end and another word are not.
#[test]
fn what_is_published_of_a_core_setting_is_what_a_value_is_held_to() {
    use crate::settings::own::{core_settings, refusal};

    let mut bounded = 0;
    for setting in core_settings().iter().filter(|one| !one.takes.is_empty()) {
        bounded += 1;
        let taken = |value: &str| refusal(setting.name, value).is_none();
        assert!(!taken("another-word"), "{setting:?}");
        for takes in &setting.takes {
            let Some((from, to)) = takes.split_once(" to ") else {
                assert!(taken(takes), "{setting:?}");
                continue;
            };
            let (from, to) = (
                from.parse::<u32>().unwrap_or_default(),
                to.parse::<u32>().unwrap_or_default(),
            );
            assert!(
                taken(&from.to_string()) && taken(&to.to_string()),
                "{setting:?}"
            );
            assert!(
                !taken(&(i64::from(from) - 1).to_string())
                    && !taken(&(i64::from(to) + 1).to_string()),
                "{setting:?}"
            );
        }
        assert!(setting.unset.as_deref().is_some_and(taken), "{setting:?}");
    }
    assert!(bounded > 10, "{bounded}");
}

#[test]
fn the_committed_list_of_core_settings_is_the_one_declared() {
    use crate::settings::own::{core_settings, CORE_SETTINGS_PATH};

    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(CORE_SETTINGS_PATH);
    let committed: serde_json::Value = std::fs::read_to_string(at)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    assert_eq!(
        Some(committed),
        serde_json::to_value(core_settings()).ok(),
        "{CORE_SETTINGS_PATH} is out of date: regenerate it with `just core-settings`"
    );
}
